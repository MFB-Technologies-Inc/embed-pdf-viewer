/**
 * The wire between JavaScript values and `WasmKernel`'s canonical JSON
 * (`crates/epdf-web/src/exports.rs` has the protocol):
 *
 *   - A capability arrives described, member name to
 *     `{"$ref": n, "pinned": true}`. It becomes one object per description,
 *     so one per (plugin, document): the kernel memoizes descriptions, so
 *     the same capability always describes to the same text, and pins
 *     their refs.
 *   - A `$ref` becomes a function that encodes its arguments, calls
 *     `invoke_ref` and maps the outcome. Once a function made from an
 *     unpinned ref is garbage, a `FinalizationRegistry` asks the kernel to
 *     `release_ref` it; the engine runs that callback when it chooses, so
 *     this bounds the kernel's ref table over time, not at once. A released
 *     id showing up again throws. A function argument becomes
 *     `{"$fn": "js:<id>"}`, one id per function however often it crosses,
 *     and stays in the table until the kernel's `release_js(id)` says no
 *     callback holds it (the kernel counts those per id, so one release
 *     means all of them), or, one the kernel never made a callback from,
 *     until a task later (`sweep`). The same function passed after that
 *     crosses under a new id; the kernel calling a released id throws. An
 *     `AbortSignal` argument is taken out and aborts the call's promise
 *     instead; one in the options that has already aborted crosses as
 *     `{"$signal": {aborted, reason}}`. A `Blob` argument (a picked `File`) is read to bytes first
 *     (`readBinarySources`), so its call waits for the read and answers a
 *     promise; a `Blob` that reaches the encoder anyway throws.
 *   - A signature trust request the kernel hands a port (`{ use, at, atKind, check, ... }`)
 *     carries its check as a number, the check's id
 *     (`crates/plugins/signature/src/harness.rs`, `ScriptedTrust::request_json`). Each id
 *     becomes one fresh `{}`, the same object for every request of that check, as upstream's
 *     `validateSignatures()` hands one object to them all, so a port can answer one check from
 *     one version of its sources. The kernel never says when a check ends, and its requests
 *     follow one another, with engine reads between them: an object is kept while a request
 *     of its check is being answered, and the last `KEPT_CHECKS` checks' objects after that.
 *   - `{"$promise": n}` becomes a promise with an `abort(reason)`,
 *     `{"$host": n}` the engine bridge's live value, `{"$file": {name, type,
 *     bytes}}` a `File`, `$set` and `$map` the
 *     collections, and the command context's `{"$kernel": ...}` markers
 *     closures over this wire.
 *   - A closed document's capabilities come back from `take_evicted` as
 *     the texts they described to (`evict`): each proxy leaves the cache,
 *     and its refs, no longer pinned, are held weakly and released like
 *     any other.
 *   - Once the kernel is freed (`dispose`), a call through this wire throws
 *     `[core-wasm] kernel destroyed`, and what the engine or a timer runs
 *     later (a finalizer's release, an abort, the kernel's own releases)
 *     does nothing.
 *
 * Reference stability. React selectors compare by reference, so a getter
 * that answers a fresh object on every call loops `useSyncExternalStore`.
 * Every call's decoded result is cached by (ref, argument JSON), but only
 * while no other real call has landed since: any `invoke_ref` that is not
 * itself served from the cache clears every entry first (the store's change
 * notification can lag behind a mutation made from inside a change listener,
 * so caching cannot wait for it). A real call whose answer text matches the
 * last answer for the same (ref, argument JSON), ref ids aside, reuses the
 * value that answer decoded to, so two getters read in turn (`useSurface`
 * reads `isOpen` and `getSurface`) do not cost each other their references.
 * The new answer's own ref ids are then never decoded, so no function made
 * from them can ever be collected to release them: they are released on
 * the spot instead.
 * `getState` does the same per slice. A call whose member makes something
 * new (`create*`, `register*`, `on*`) is not cached or reused; neither is
 * `undefined`, a throw or a promise. A call during which the store changed
 * is not cached, and a callback from the kernel (`callJs`) clears the cache
 * if the store has moved since it was filled.
 */
import {
  CancelledError,
  PluginError,
  type PluginErrorCode,
  type SettingsChangedEvent,
  type Unsubscribe,
  toPluginError,
} from '@embedpdf/core';
import {
  Canonical,
  canonical,
  decode,
  decodeText,
  errorSpec,
  isAbortSignal,
  isPlainJson,
  needsDecode,
  primitiveArgsJson,
  put,
  unescapeKey,
  type DecodeHook,
  type EngineBridge,
} from './engine-bridge';
import {
  decodeAnswer,
  decodeState,
  importEntries,
  literalArgs,
  plainChangedKeys,
} from './literal-keys';
import {
  hasBlob,
  mapBlobs,
  prepareArgs,
  preparedPrint,
  readBinarySources,
  rehydrate,
} from './rehydrate';

/** What this package uses of `WasmKernel` (`wasm/epdf_web.d.ts`). */
export interface RustKernel {
  capability(tokenName: string, docId?: string | null): string;
  try_capability(tokenName: string, docId?: string | null): string | undefined;
  documents(): string;
  invoke_ref(id: number, argsJson: string): string;
  release_ref(id: number): void;
  /** The description texts of closed documents' capabilities, as a JSON
   *  array, each handed out once. */
  take_evicted(): string;
  /** Forget the capability `text` describes: its refs are no longer pinned. */
  release_capability(text: string): void;
  promise(id: number): Promise<unknown>;
  abort_promise(id: number, reasonJson?: string | null): void;
  state_json(): string;
  /** Moves whenever `state_json` could answer differently. */
  state_revision(): number;
  /** Moves whenever core changes: the documents, and so the capabilities
   *  `try_capability` can answer. */
  core_revision(): number;
  /** `{"core": n, "plugins": {"<key>": n}}`: a revision per part of
   *  `state_json`. */
  state_revisions(): string;
  /** `state_json().core` as text. */
  core_text(): string;
  /** `state_json().plugins[key]` as text, or `undefined`. */
  slice_text(key: string): string | undefined;
  subscribe(listener: () => void): number;
  unsubscribe(id: number): void;
  /** `doc.sync.<member>(...args)` on a document's engine handle; answers a
   *  promise id. */
  sync_call(docId: string, member: string, argsJson: string): number;
  /** `doc.sync.onChange`: `listener(changeJson)` until `unsubscribe` with
   *  the id this returns, or until the document closes. Throws the canonical
   *  error. */
  sync_on_change(docId: string, listener: (changeJson: string) => void): number;
  /** `doc.sync.order`: `'client'`, `'server'`, or `undefined` without sync.
   *  Throws the canonical error for a document that is not open. */
  sync_order(docId: string): string | undefined;
  /** `doc.sync.onPending`: `listener()` until `unsubscribe` with the id this
   *  returns, or until the document closes. Throws the canonical error. */
  sync_on_pending(docId: string, listener: () => void): number;
  /** `doc.sync.recovery`'s readable members as JSON text, or `null`. */
  sync_recovery(docId: string): string;
  /** `doc.sync.recovery.onFailure`: `listener(outcome)` until `unsubscribe`
   *  with the id this returns, or until the document closes. */
  sync_recovery_on_failure(docId: string, listener: (outcome: string) => void): number;
  /** Whether a live Rust callback made from `{"$fn": "js:<id>"}` holds
   *  that function. */
  holds_js(id: string): boolean;
  status(): string;
  scope_of(tokenName: string): string;
  /** The kernel's viewer settings with no token, else `settingsOf(token)`'s,
   *  as JSON text. */
  get_settings(tokenName?: string): string;
  /** Moves whenever `get_settings` for the same token could answer
   *  differently. */
  settings_revision(tokenName?: string): number;
  update_settings(tokenName: string | undefined, changesJson: string): void;
  reset_settings(tokenName?: string): void;
  /** `listener(eventJson)` until `unsubscribe` with the id this returns. */
  on_settings_changed(tokenName: string | undefined, listener: (eventJson: string) => void): number;
  start(): Promise<unknown>;
  destroy(): Promise<unknown>;
  /** The harness's live-table counts plus `described`, as JSON text. */
  debug_counts(): string;
  /** wasm-bindgen's: drop the Rust side. Nothing may call it again. */
  free(): void;
}

export type RustKernelClass = new (
  pluginsJson: string,
  engine: EngineBridge,
  callJs: (id: string, argsJson: string) => unknown,
  releaseJs: (id: string) => void,
  settingsJson?: string,
  nextFrame?: (run: (timeMs: number) => void) => unknown,
  fetchUrl?: (url: string, pin?: string) => unknown,
  hostJson?: string,
) => RustKernel;

type Fn = (...args: unknown[]) => unknown;
type Outcome = { returned: unknown } | { threw: unknown } | { promise: number };

/** Members whose result is something new on every call: render's
 *  `reportPicture` opens a new report each time (one per mounted layer, and
 *  a closed one must never answer for its successor), and
 *  `handOverPictures` a new give-back. */
const MAKES_NEW = /^(create|register|on[A-Z]|subscribe|reportPicture$|handOverPictures$)/;

/** How many distinct calls keep their last answer for reuse. */
const ANSWERS_KEPT = 4096;

// Answer reuse (below) assumes a returned ref's behavior is fully determined
// by its answer's text (ref ids blanked) or by live state it reads afresh on
// each call, never by which physical ref id it happens to hold.
const REF_ID = /\{"\$ref":\d+\}/g;
/** The same, capturing the id. A pinned or reusable ref (a member after the id)
 *  matches neither, so answer reuse compares it as text and never releases
 *  it. */
const REF_IDS = /\{"\$ref":(\d+)\}/g;

const refIds = (text: string): Set<number> =>
  new Set(Array.from(text.matchAll(REF_IDS), (match) => Number(match[1])));

/** The signature plugin's members that answer a promise whatever is wrong with
 *  their input. `finishSigning` is its `finish()` (`Wire.proxy`). */
const SIGNS = new Set(['sign', 'prepareSignature', 'finishSigning']);

/** Its members that look at the signal before they use the rest of their input:
 *  with one that has already aborted, the bridge doesn't read that rest. */
const CANCELLED_FIRST = new Set(['sign', 'prepareSignature']);

/** How many checks whose requests have all been answered keep their objects (see the header):
 *  a check whose next request comes after this many newer checks got one gets a new object. */
// RISK: sound only while at most 16 checks interleave. One check is one validation of one
// document, so 17 or more signed documents validating at once (after `openAll`) can evict the
// oldest, longest-running check between its requests; its next request then carries a fresh
// `{}`. No answer is lost, but "one object for the whole check", which a trust-list port keys
// its one-version-per-check rule on, silently breaks. The fix is an end signal from Rust (a
// `TrustCheck` drop releasing its id, as `release_js` does for callbacks), which needs
// `crates/epdf-web` (decisions.md, CU-SC5-D1).
const KEPT_CHECKS = 16;

/** A signature trust or qualification request, its `check` still the id the kernel sent. */
const isTrustRequest = (
  value: unknown,
): value is { use: string; atKind: string; check: number | object } =>
  value !== null &&
  typeof value === 'object' &&
  typeof (value as { check?: unknown }).check === 'number' &&
  typeof (value as { atKind?: unknown }).atKind === 'string' &&
  typeof (value as { use?: unknown }).use === 'string';

const isThenable = (value: unknown): value is PromiseLike<unknown> =>
  value !== null &&
  (typeof value === 'object' || typeof value === 'function') &&
  typeof (value as { then?: unknown }).then === 'function';

const isRef = (value: unknown): value is { $ref: number; pinned?: boolean; reusable?: boolean } =>
  value !== null &&
  typeof value === 'object' &&
  typeof (value as { $ref?: unknown }).$ref === 'number';

/** Every pinned ref id in a parsed description. */
function pinnedIds(value: unknown, out: number[] = []): number[] {
  if (isRef(value)) {
    if (value.pinned === true) out.push(value.$ref);
  } else if (value !== null && typeof value === 'object') {
    for (const member of Object.values(value)) pinnedIds(member, out);
  }
  return out;
}

const DESTROYED = '[core-wasm] kernel destroyed';

/** A `Blob` at the encoder: `Wire.call` reads every one it can reach
 *  first, so this one sits somewhere `readBinarySources` does not look. */
function unprepared(member: string | undefined): never {
  const error = new Error(`[core-wasm] a Blob reached the encoder unprepared: ${member ?? ''}`);
  console.error(error);
  throw error;
}

/** A signal that fired before the call, its `reason` already canonical. */
const abortedSignal = (reason: unknown): Canonical =>
  new Canonical({ $signal: { aborted: true, reason } });

/** Canonical JSON to live values for a thrown error's members when no
 *  wire is at hand: a `$host` stays its marker. */
const decodeLoose = (value: unknown) => decode(value, (n) => ({ $host: n }));

/** A canonical `{"$error": {...}}` (or anything thrown) as an `Error` with
 *  its `name`, `code` and other members. The kernel's `PluginError` and
 *  `CancelledError` come back as those classes, so `isPluginError` and
 *  `isCancelled` hold. Canonical JSON carries no class, so the name decides.
 *  Members go through `decodeValue` (`Wire.decode` where the caller has a
 *  wire), and a nested `$error` (a `cause`) becomes an `Error` too. */
export function toError(
  thrown: unknown,
  decodeValue: (value: unknown) => unknown = decodeLoose,
): Error {
  const spec = (thrown as { $error?: Record<string, unknown> } | null)?.$error;
  if (!spec) return thrown instanceof Error ? thrown : new Error(String(thrown));
  const { name, message: raw, ...members } = spec;
  const message = typeof raw === 'string' ? raw : String(raw);
  const live: Record<string, unknown> = {};
  for (const [key, member] of Object.entries(members)) {
    const value =
      member !== null && typeof member === 'object' && '$error' in member
        ? toError(member, decodeValue)
        : decodeValue(member);
    if (value !== undefined) put(live, unescapeKey(key), value);
  }
  let error: Error;
  if (name === 'PluginError') {
    const { code, capability, cause, details, ...rest } = live;
    error = new PluginError(code as PluginErrorCode, String(capability), message, {
      cause,
      details,
    });
    Object.assign(error, rest);
  } else if (name === 'CancelledError') {
    error = new CancelledError('');
    error.message = message;
    Object.assign(error, live);
  } else {
    error = new Error(message);
    if (typeof name === 'string') error.name = name;
    Object.assign(error, live);
  }
  return error;
}

/** Run a kernel export, turning its canonical throw into an `Error`. */
export function rusty<T>(run: () => T): T {
  try {
    return run();
  } catch (error) {
    throw toError(error);
  }
}

/** `documents.open` and `documents.openAll`: their bytes only pass through
 *  the kernel. */
const OPENS = /^open(All)?$/;

/** Members that only read: their calls change no state, so answers cached
 *  before them stay good while the store's revision holds. */
const READS = /^(get|list|is|has|can|resolve)[A-Z]/;

/**
 * Members whose first argument the kernel keeps without reading and answers
 * back unchanged: it crosses as the bridge's own `$host` value, so a later
 * read decodes to the very object the caller handed over. render's
 * `handOverPictures` painter is one: only the page layers call it, and
 * `getPicturePainter()` must answer it by identity. The kernel releases the
 * host id with its last hold on the value.
 */
const HELD_FIRST = new Set(['handOverPictures']);

/** Settings carry literal locale data alongside live loader references. */
function mapI18nLoaders(settings: unknown, map: (loader: unknown) => unknown): unknown {
  if (
    !settings ||
    typeof settings !== 'object' ||
    !('loaders' in settings) ||
    !settings.loaders ||
    typeof settings.loaders !== 'object'
  ) {
    return settings;
  }
  return {
    ...settings,
    loaders: Object.fromEntries(
      Object.entries(settings.loaders)
        .filter(([, loader]) => loader !== undefined)
        .map(([code, loader]) => [code, map(loader)]),
    ),
  };
}

/** Locale data as the i18n plugin reads it: its keys are the app's own
 *  translation keys, which `t()` looks up as they are, so none is escaped.
 *  The plugin reads it as text alone, and never as a mark. */
function literalLocales(value: unknown): unknown {
  const text = JSON.stringify(value) as string | undefined;
  return text === undefined ? value : new Canonical(JSON.parse(text));
}

const UNPAIRED_SURROGATE = /[\uD800-\uDFFF]/u;

/** Leave room for the enclosing call below serde_json's 128-container limit. */
function isAbortReasonJson(value: unknown, depth = 120): boolean {
  if (typeof value === 'string') return !UNPAIRED_SURROGATE.test(value);
  if (typeof value === 'number') return Number.isFinite(value);
  if (value === null || typeof value !== 'object') return true;
  return (
    depth > 0 &&
    Object.entries(value).every(
      ([key, inner]) => !UNPAIRED_SURROGATE.test(key) && isAbortReasonJson(inner, depth - 1),
    )
  );
}

export class Wire {
  private attached!: RustKernel;
  /** Set by `dispose`, once the kernel is freed. */
  private dead = false;
  private version = 0;
  /** Every function the kernel may still call, by id, until `releaseJs`. */
  private readonly fns = new Map<number, Fn>();
  private readonly fnIds = new Map<Fn, number>();
  /** A loader read from this kernel can be written back under its original ref. */
  private readonly i18nLoaderRefs = new WeakMap<Fn, number>();
  /** What these answer is a locale (`literalLocales`). */
  private readonly i18nLoaders = new WeakSet<Fn>();
  /** Only i18n's own settings callbacks need literal locale data. */
  private readonly i18nSettingsListeners = new WeakSet<Fn>();
  private readonly settingsAbortListeners = new Set<Unsubscribe>();
  /** Ids are never reused, so one below this that `fns` lacks was released. */
  private nextFn = 0;
  /** A trust request's check object by the id the kernel sent, oldest first, with how many
   *  of its requests are being answered (`trustCheck`). */
  private readonly checks = new Map<number, { check: object; asking: number }>();
  /** Ids handed over since the last `sweep`, which the kernel may never
   *  have made a callback from. */
  private unswept = new Set<number>();
  private sweepQueued = false;
  /** Ids in a promise's settled value, encoded but not yet read by the
   *  kernel, with how many such values carry each: `releaseJs` leaves these
   *  alone (see `encodeInFlight`). */
  private readonly inFlight = new Map<number, number>();
  /** A capability's own refs, kept for good, as the kernel keeps them. */
  private readonly pinned = new Map<number, Fn>();
  /** Every other ref's function, held weakly: `released` hands the id back
   *  to the kernel once the function is collected. */
  private readonly loose = new Map<number, WeakRef<Fn>>();
  /** Each loose ref's registration with `released`, to cancel it. */
  private readonly looseTokens = new Map<number, object>();
  private readonly released = new FinalizationRegistry<number>((id) => {
    if (this.dead) return;
    this.loose.delete(id);
    this.looseTokens.delete(id);
    this.attached.release_ref(id);
  });
  private readonly proxies = new Map<string, object>();
  private results = new Map<string, unknown>();
  /** Each (ref, argument JSON)'s last answer, ref ids blanked, and the value
   *  it decoded to, kept across `bump`: an answer whose text has not changed
   *  decodes to the value it did last time. `text` is the answer `value`
   *  was decoded from, whose refs it holds. Cleared whole past
   *  `ANSWERS_KEPT` keys. */
  private answers = new Map<string, { shape: string; text: string; value: unknown }>();
  private state: { revision: number; value: unknown } | undefined;
  private capabilities = new Map<string, object | null>();
  private capabilitiesRevision = -1;
  /** Workspace capabilities as documents see them, by token and id, then by
   *  description, for as long as somebody holds one (upstream's
   *  `sharedByKey`): an id needs no document, so ids come and go without end. */
  private readonly views = new Map<string, WeakRef<object>>();
  private readonly viewsByText = new Map<string, WeakRef<object>>();
  private readonly freedViews = new FinalizationRegistry<{ key: string; text: string }>(
    ({ key, text }) => {
      if (this.dead) return;
      // Asked for again meanwhile, each has a new object.
      if (!this.views.get(key)?.deref()) this.views.delete(key);
      if (this.viewsByText.get(text)?.deref() || this.proxies.has(text)) return;
      // Once: a capability asked for with several ids is in here for each.
      if (!this.viewsByText.delete(text)) return;
      this.attached.release_capability(text);
      this.loosen([text]);
    },
  );
  /** Whether each token asked for with a document names a workspace capability. */
  private readonly workspaceTokens = new Map<string, boolean>();
  /** Where the kernel's lifecycle stands, as far as the capability cache
   *  cares (`cacheable`). `kernel.ts` sets `started` once `start()` resolves
   *  and `ending` when `destroy()` is called; the kernel cannot leave
   *  `started` any other way, so only before that is its status read. */
  lifecycle: 'unknown' | 'started' | 'ending' = 'unknown';
  /** How many times the kernel's `subscribe` listener has fired
   *  (`kernel.ts` counts them). A call during which it moved changed the
   *  store, so its answer is not cached. */
  changes = 0;
  /** Each slice's JSON text and decoded value, by path (`core`,
   *  `plugins.stage`), from the last `getState` that parsed. */
  private slices = new Map<string, { revision: number; text: string; value: unknown }>();

  /** `createAsset` with the stamp plugin's fonts (`./stamp-fonts`), when it was given some. */
  stampFonts?: (createAsset: Fn) => Fn;

  constructor(private readonly bridge: EngineBridge) {}

  /** The kernel, once it is built (it needs `callJs` to build). */
  attach(rust: RustKernel): void {
    this.attached = rust;
  }

  /** Whether the kernel is freed. */
  get gone(): boolean {
    return this.dead;
  }

  /** Functions the kernel still calls when it is freed (`outliving`). */
  private readonly teardowns = new WeakSet<Fn>();

  /** `teardown`, which the kernel can also call once it is freed: work it began before may end
   *  after it, and what that made has to be let go of. */
  outliving(teardown: () => void): Fn {
    this.teardowns.add(teardown);
    return teardown;
  }

  /** The kernel, for an explicit call: throws once it is freed, rather than
   *  letting wasm-bindgen answer with a null pointer. */
  get rust(): RustKernel {
    if (this.dead) throw new Error(DESTROYED);
    return this.attached;
  }

  /** The kernel is freed: forget everything it handed over or was handed,
   *  and make every later call throw. */
  dispose(): void {
    this.dead = true;
    for (const detach of this.settingsAbortListeners) detach();
    this.settingsAbortListeners.clear();
    for (const [id, fn] of this.fns) if (!this.teardowns.has(fn)) this.fns.delete(id);
    this.fnIds.clear();
    this.unswept.clear();
    this.inFlight.clear();
    this.pinned.clear();
    this.loose.clear();
    this.looseTokens.clear();
    this.proxies.clear();
    this.views.clear();
    this.viewsByText.clear();
    this.results = new Map();
    this.answers = new Map();
    this.slices = new Map();
    this.state = undefined;
  }

  /** Drop the proxies of closed documents' capabilities (`take_evicted`),
   *  and the answers their members' calls left for reuse. Their refs are
   *  unpinned in the kernel, so each function here is held weakly from now
   *  on and released once collected, as a loose ref's is; one that was
   *  never decoded is released at once. Safe to call with nothing to
   *  evict: `capability`/`tryCapability` also call this, so a text this
   *  call already drained is the common case, not an error. */
  evict(): void {
    if (this.dead) return;
    const texts = JSON.parse(this.attached.take_evicted()) as string[];
    // A closed document's proxies must not outlive it in the capability
    // cache: they hold its refs, and through them its images.
    if (texts.length > 0) this.capabilities = new Map();
    this.loosen(texts);
  }

  /** Let go of the capabilities described as `texts`, which the kernel no
   *  longer pins. */
  private loosen(texts: readonly string[]): void {
    const evicted = new Set<number>();
    for (const text of texts) {
      this.proxies.delete(text);
      for (const id of pinnedIds(JSON.parse(text))) {
        evicted.add(id);
        const fn = this.pinned.get(id);
        this.pinned.delete(id);
        if (!fn) {
          this.attached.release_ref(id);
          continue;
        }
        const token = {};
        this.loose.set(id, new WeakRef(fn));
        this.looseTokens.set(id, token);
        this.released.register(fn, id, token);
      }
    }
    if (evicted.size === 0) return;
    // Keyed `${ref}:${argument JSON}` (see `call`).
    const stale = (key: string) => evicted.has(Number(key.slice(0, key.indexOf(':'))));
    for (const key of [...this.answers.keys()]) if (stale(key)) this.answers.delete(key);
    for (const key of [...this.results.keys()]) if (stale(key)) this.results.delete(key);
  }

  /** The store changed: every cached result is stale. */
  bump(): void {
    this.version++;
    this.results = new Map();
  }

  /** The store revision `results` holds answers for. */
  private resultsRevision = -1;

  /** Drop `results` if the store has moved since they were cached. The
   *  revision moves on every change, before listeners hear of it
   *  (`Store::revision`), so this sees a change whose notification the
   *  store deferred. */
  private sync(): void {
    let revision: number;
    try {
      // Not yet attached (a callback while the kernel is being built), or
      // a kernel that can't be read from here (one being destroyed holds
      // itself exclusively): nothing cached can be trusted.
      revision = this.attached.state_revision();
    } catch {
      this.bump();
      this.resultsRevision = -1;
      return;
    }
    if (revision === this.resultsRevision) return;
    this.bump();
    this.resultsRevision = revision;
  }

  /** After a real call: one that may have changed state outside the store
   *  (a registry, a handler list) drops every cached answer; a read keeps
   *  them unless it moved the store. */
  private settle(member: string): void {
    if (!READS.test(member)) this.bump();
    this.sync();
  }

  /** `value` as canonical JSON (an object, not text). `member` names the
   *  call it is encoded for in the error a `Blob` throws. */
  encode(
    value: unknown,
    signals?: AbortSignal[],
    member?: string,
    blob = () => unprepared(member),
  ): unknown {
    const opens = member !== undefined && OPENS.test(member);
    return canonical(value, {
      hold: this.bridge.hold,
      fn: (f) => {
        const id = this.fnId(f);
        // A source the kernel calls for the document's input.
        if (opens) this.sources.add(id);
        return { $fn: `js:${id}` };
      },
      signal: signals ? (s) => signals.push(s) : undefined,
      blob,
      bytes: opens ? this.holdBytes : undefined,
    });
  }

  /** Abort must reach the native promise even when the reason cannot cross. */
  private prepareAbortReason(reason: unknown): { json: string; value: unknown } | undefined {
    if (reason === undefined) return undefined;
    try {
      const json = JSON.stringify(
        this.encode(reason, undefined, undefined, () => {
          throw new TypeError('a Blob cannot cross as an abort reason');
        }),
      );
      if (json === undefined) return undefined;
      const value: unknown = JSON.parse(json);
      return isAbortReasonJson(value) ? { json: JSON.stringify(value), value } : undefined;
    } catch {
      return undefined;
    }
  }

  /** A document's bytes, held here instead of inlined: the kernel only
   *  passes an open source on to the engine, whose bridge decodes the
   *  `$host` back to this same array, so the bytes never cross. The kernel
   *  releases it with the last session that can open it. */
  private readonly holdBytes = (bytes: Uint8Array) => ({ $host: this.bridge.hold(bytes) });

  /** Functions passed to `open`/`openAll` as a source: what they produce
   *  holds its bytes too. An id leaves with its function. */
  private readonly sources = new Set<number>();

  decode(value: unknown): unknown {
    return decode(value, this.bridge.host, this.hook);
  }

  decodeI18nSettings(settings: unknown): unknown {
    return mapI18nLoaders(settings, (reference) => {
      if (!isRef(reference)) return reference;
      const loader = this.ref(reference.$ref, 'loadLocale', false, true);
      this.i18nLoaderRefs.set(loader, reference.$ref);
      return loader;
    });
  }

  /** i18n's settings or config, ready for `encode`. */
  i18nSettings(settings: unknown): unknown {
    const mapped = mapI18nLoaders(settings, (loader) => {
      if (typeof loader !== 'function') return loader;
      const reference = this.i18nLoaderRefs.get(loader as Fn);
      if (reference !== undefined) return new Canonical({ $i18nLoaderRef: reference });
      this.i18nLoaders.add(loader as Fn);
      return loader;
    });
    if (!mapped || typeof mapped !== 'object' || !('locales' in mapped)) return mapped;
    return { ...mapped, locales: literalLocales(mapped.locales) };
  }

  subscribeSettings(signal: AbortSignal | undefined, subscribe: () => Unsubscribe): Unsubscribe {
    if (!signal) return subscribe();
    if (signal.aborted) return () => {};
    const unsubscribe = subscribe();
    const detach = () => signal.removeEventListener('abort', off);
    const off = () => {
      if (!this.settingsAbortListeners.delete(detach)) return;
      detach();
      unsubscribe();
    };
    this.settingsAbortListeners.add(detach);
    signal.addEventListener('abort', off, { once: true });
    if (signal.aborted) off();
    return off;
  }

  /** JSON `text` parsed and decoded (`decodeText`). */
  private decodeText(text: string): unknown {
    return decodeText(text, this.bridge.host, this.hook);
  }

  /** `encode` for a value the kernel reads later, not during the call that
   *  encodes it: a `callJs` promise's settled value, which Rust's `from_js`
   *  takes on a microtask of its own. Until then, a release of one of its
   *  ids (the kernel dropping the last callback on the same function, from
   *  some other call in between) must not forget the function the value is
   *  about to hand over; the kernel says `release_js` again once it drops
   *  the callbacks it makes from this value. The next task runs after every
   *  microtask, so the kernel has read the value by then. */
  private encodeInFlight(value: unknown, bytes?: (bytes: Uint8Array) => unknown): unknown {
    const ids: number[] = [];
    const out = canonical(value, {
      hold: this.bridge.hold,
      blob: () => unprepared('a callback value'),
      bytes,
      fn: (f) => {
        const id = this.fnId(f);
        ids.push(id);
        this.inFlight.set(id, (this.inFlight.get(id) ?? 0) + 1);
        return { $fn: `js:${id}` };
      },
    });
    if (ids.length > 0) {
      setTimeout(() => {
        for (const id of ids) {
          const left = (this.inFlight.get(id) ?? 1) - 1;
          if (left > 0) this.inFlight.set(id, left);
          else this.inFlight.delete(id);
        }
      }, 0);
    }
    return out;
  }

  /** The function that crossed as `name` (`js:<id>`), while the kernel holds it. */
  functionOf(name: string): Fn | undefined {
    return this.fns.get(Number(name.slice('js:'.length)));
  }

  /** Whether JavaScript is asking for a file, in the call that asks. */
  private picking = false;

  /** Whether the pick being made now is JavaScript's own (`pickFile` of a platform proxy), which
   *  wants the file as it is: read once, by the pick itself. */
  takePicking(): boolean {
    const picking = this.picking;
    this.picking = false;
    return picking;
  }

  /** `release_js`: no callback in the kernel holds function `id` any more. */
  readonly releaseJs = (id: string): void => {
    const n = Number(id);
    if (this.dead) return void this.fns.delete(n);
    if (this.inFlight.has(n)) return;
    const fn = this.fns.get(n);
    if (!fn) {
      if (n < this.nextFn) console.warn(`[core-wasm] release_js(${id}): already released`);
      return;
    }
    this.fns.delete(n);
    this.fnIds.delete(fn);
    this.sources.delete(n);
  };

  /** `call_js`: a `$fn` callback's call from the kernel. */
  readonly callJs = (id: string, argsJson: string): unknown => {
    if (this.dead) {
      const teardown = this.fns.get(Number(id));
      if (!teardown || !this.teardowns.has(teardown)) throw new Error(DESTROYED);
      teardown();
      return this.encode(undefined);
    }
    // A callback from inside a kernel call: the store may have moved since
    // anything was cached, with its notification still to come.
    this.sync();
    const n = Number(id);
    const fn = this.fns.get(n);
    if (!fn) {
      if (n < this.nextFn) {
        const error = new Error(`[core-wasm] js function ${id} was released`);
        console.error(error);
        throw error;
      }
      throw new Error(`[core-wasm] no JavaScript function ${id}`);
    }
    const args = (
      this.i18nSettingsListeners.has(fn) ? JSON.parse(argsJson) : this.decodeText(argsJson)
    ) as unknown[];
    // Every event the kernel sends is a listener's only argument.
    if (args.length === 1) plainChangedKeys(args[0]);
    const answered = args.length === 1 ? this.trustCheck(args[0]) : undefined;
    let out: unknown;
    try {
      out = fn(...args);
    } catch (error) {
      answered?.();
      throw this.thrown(error);
    }
    const locale = this.i18nLoaders.has(fn);
    if (!isThenable(out)) {
      answered?.();
      if (locale) return this.encode(literalLocales(out));
      return this.sources.has(n) ? this.encodeInFlight(out, this.holdBytes) : this.encode(out);
    }
    return Promise.resolve(out).then(
      // `readBinarySources`, not `readBlobs`: the file picker answers
      // `{ data: file }`, and an attachment needs the file's name.
      async (value) => {
        answered?.();
        return this.encodeInFlight(
          locale ? literalLocales(value) : await readBinarySources(value),
          this.sources.has(n) ? this.holdBytes : undefined,
        );
      },
      (error) => {
        answered?.();
        throw this.thrown(error);
      },
    );
  };

  /** What a callback threw, for the kernel. Upstream tells its own errors by class
   *  (`toPluginError`), so the class crosses beside the error: not every error with
   *  the name `PluginError` is one. */
  private thrown(error: unknown): unknown {
    const spec = errorSpec(error, (v) => this.encode(v)) as object;
    if (error instanceof PluginError) return { ...spec, $class: 'PluginError' };
    if (error instanceof CancelledError) return { ...spec, $class: 'CancelledError' };
    return spec;
  }

  /** Each snapshot object by the function for its picture, and the other way
   *  round, so that both stay while either is held. */
  private readonly snapshots = new WeakMap<object, object>();

  /** The render plugin's snapshot (`snapshot_json` in `crates/plugins/render/src/harness.rs`):
   *  one object per snapshot, wherever it is told, its picture made a promise once. */
  private snapshot(told: Record<string, unknown>): object {
    const image = told.image as () => Promise<unknown>;
    let snapshot = this.snapshots.get(image);
    if (!snapshot) {
      const picture = image();
      picture.catch(() => {}); // nobody may ever ask for it
      snapshot = { ...told, image: picture };
      this.snapshots.set(image, snapshot);
      this.snapshots.set(snapshot, image);
    }
    return snapshot;
  }

  /** A trust request's `check` id swapped for that check's object (see the header), and what
   *  to call once the port has answered it; `undefined` for any other argument. */
  private trustCheck(request: unknown): (() => void) | undefined {
    if (!isTrustRequest(request)) return undefined;
    const id = request.check as number;
    let held = this.checks.get(id);
    if (!held) {
      held = { check: {}, asking: 0 };
      this.checks.set(id, held);
    }
    held.asking += 1;
    request.check = held.check;
    const asked = held;
    return () => {
      asked.asking -= 1;
      let over = this.checks.size - KEPT_CHECKS;
      for (const [old, kept] of this.checks) {
        if (over <= 0) break;
        if (kept.asking > 0) continue;
        this.checks.delete(old);
        over -= 1;
      }
    };
  }

  /** `kernel.capability(token, doc)` as its proxy. Drains `take_evicted`
   *  first (see `evict`'s doc comment): a document close is picked up here
   *  even if the kernel's own `closed` listener
   *  (`crates/epdf-web/src/exports.rs`, which fills the evicted list) has
   *  not yet run ahead of whatever registered this wire's `onClosed`
   *  eviction. Not done in `bump`, which runs on every store change: a
   *  lookup here is the only place an evicted proxy could be handed out
   *  again, so draining on the lookup is enough. */
  capability(tokenName: string, doc?: string | null): object {
    if (doc != null && this.isWorkspace(tokenName)) {
      return this.view(tokenName, doc, () => this.rust.capability(tokenName, doc))!;
    }
    const key = this.capabilityKey(tokenName, doc);
    const cached = key === undefined ? undefined : this.capabilities.get(key);
    if (cached) return cached;
    this.evict();
    // Throws the kernel's own refusal for a capability that isn't there.
    const found = this.proxy(
      rusty(() => this.rust.capability(tokenName, doc ?? null)),
      tokenName,
    );
    if (key !== undefined) this.capabilities.set(key, found);
    return found;
  }

  tryCapability(tokenName: string, doc?: string | null): object | null {
    if (doc != null && this.isWorkspace(tokenName)) {
      return this.view(tokenName, doc, () => this.rust.try_capability(tokenName, doc));
    }
    const key = this.capabilityKey(tokenName, doc);
    if (key !== undefined && this.capabilities.has(key)) return this.capabilities.get(key) ?? null;
    this.evict();
    const text = rusty(() => this.rust.try_capability(tokenName, doc ?? null));
    const found = text === undefined || text === null ? null : this.proxy(text, tokenName);
    if (key !== undefined) this.capabilities.set(key, found);
    return found;
  }

  private isWorkspace(tokenName: string): boolean {
    let workspace = this.workspaceTokens.get(tokenName);
    if (workspace === undefined) {
      workspace = rusty(() => this.rust.scope_of(tokenName)) === 'workspace';
      this.workspaceTokens.set(tokenName, workspace);
    }
    return workspace;
  }

  /** A workspace capability as document `doc` sees it: `ask`'s description
   *  as its proxy, the same one while anybody holds it. A plugin that
   *  declares no view of its own answers its capability itself, which may
   *  already have a proxy. */
  private view(tokenName: string, doc: string, ask: () => string | undefined): object | null {
    const key = `${tokenName}\u0000${doc}`;
    if (this.cacheable()) {
      const live = this.views.get(key)?.deref();
      if (live) return live;
    }
    const text = rusty(ask);
    if (text === undefined || text === null) return null;
    let view = this.proxies.get(text) ?? this.viewsByText.get(text)?.deref();
    if (!view) {
      view = this.build(text, tokenName);
      this.viewsByText.set(text, new WeakRef(view));
    }
    this.views.set(key, new WeakRef(view));
    this.freedViews.register(view, { key, text });
    return view;
  }

  /** Whether the kernel's answers may be cached: not once it is
   *  `destroying` or `failed`, when it refuses or answers null where a
   *  cached proxy would still be served. */
  private cacheable(): boolean {
    if (this.lifecycle === 'started') return true;
    if (this.lifecycle === 'unknown') {
      const status = this.rust.status();
      if (status === 'created' || status === 'starting' || status === 'started') return true;
    }
    this.capabilities = new Map();
    return false;
  }

  /** The key into `capabilities`, emptied first if core moved, or
   *  `undefined` while nothing may be cached (`cacheable`). Which
   *  capabilities exist, and for which documents, only changes when a
   *  document opens, closes or becomes ready, all core changes. Hooks read
   *  capabilities on every render, and each miss is an eviction check, a
   *  lookup in the kernel, and hashing the answer's description text to find
   *  its proxy. */
  private capabilityKey(tokenName: string, doc?: string | null): string | undefined {
    if (!this.cacheable()) return undefined;
    const revision = this.rust.core_revision();
    if (revision !== this.capabilitiesRevision) {
      this.capabilities = new Map();
      this.capabilitiesRevision = revision;
    }
    return `${tokenName}\u0000${doc ?? ''}`;
  }

  documents(): object {
    return this.proxy(rusty(() => this.rust.documents()));
  }

  /** The kernel's state. Core is read once per store change; each plugin's
   *  slice only when something reads it, and then only if its revision
   *  moved. Two selectors read `getState()` on every change for one part of
   *  it (i18n's slice, core's documents), and reading every changed slice
   *  for them re-read the search slice's whole hit list once per page of a
   *  search: 38 s of main thread for "the" on a 400-page document. A slice
   *  is read when it is accessed, so an outdated state's unread slice
   *  answers with the current one. */
  getState(): unknown {
    // Keyed on the store's own revision, not `version`: `version` also moves
    // on every real call (see `call`) and every callback, which does not
    // mean the store changed.
    const revision = this.rust.state_revision();
    if (this.state?.revision === revision) return this.state.value;
    const revisions = JSON.parse(this.rust.state_revisions()) as {
      core: number;
      plugins: Record<string, number>;
    };
    for (const path of [...this.slices.keys()]) {
      if (path !== 'core' && !(path.slice('plugins.'.length) in revisions.plugins)) {
        this.slices.delete(path);
      }
    }
    const core = this.part('core', revisions.core, () => this.rust.core_text());
    const plugins: Record<string, unknown> = {};
    const value = { core, plugins };
    for (const [id, pluginRevision] of Object.entries(revisions.plugins)) {
      let read = false;
      let slice: unknown;
      Object.defineProperty(plugins, id, {
        enumerable: true,
        get: () => {
          // A snapshot held past the kernel's end: the TS kernel's store
          // drops every slice on destroy, held snapshots' included, so
          // this reads as none.
          if (this.dead) return undefined;
          if (!read) {
            slice =
              this.state?.value === value
                ? this.part(`plugins.${id}`, pluginRevision, () => this.rust.slice_text(id))
                : (this.getState() as { plugins: Record<string, unknown> }).plugins[id];
            read = true;
          }
          return slice;
        },
      });
    }
    this.state = { revision, value };
    return value;
  }

  /** One part of the state: the value kept for `path` while its revision
   *  holds, or while its text does; otherwise its text, parsed. */
  private part(path: string, revision: number, read: () => string | undefined): unknown {
    const last = this.slices.get(path);
    if (last?.revision === revision) return last.value;
    const text = read() ?? 'undefined';
    if (last?.text === text) {
      this.slices.set(path, { ...last, revision });
      return last.value;
    }
    let value: unknown;
    if (text !== 'undefined') {
      // The i18n slice is data, including translation keys named like wire markers.
      value =
        path === 'plugins.i18n'
          ? JSON.parse(text)
          : decodeState(path, text, (item) => this.decode(item));
    }
    this.slices.set(path, { revision, text, value });
    return value;
  }

  /** A promise id as a promise of its decoded value, with `abort`. An
   *  engine image in it stays in the host table until the Rust side lets go
   *  of it (render's `releaseImage`, which its kept appearance pictures
   *  reach too): the render plugin answers the same pictures again. A
   *  promise is never cached or reused (`invoke`), so nothing decodes the
   *  same value twice. */
  promise(
    id: number,
    decodeValue: (value: unknown) => unknown = (value) => this.decode(value),
  ): Promise<unknown> & { abort(reason?: unknown): void } {
    const out = this.rust.promise(id).then(decodeValue, (error) => {
      throw toError(error, (v) => this.decode(v));
    }) as Promise<unknown> & { abort(reason?: unknown): void };
    // A no-op once the kernel is freed: an `AbortSignal` can fire long after.
    out.abort = (reason?: unknown) => {
      if (this.dead) return;
      this.attached.abort_promise(id, this.prepareAbortReason(reason)?.json ?? null);
    };
    return out;
  }

  /** Live entries in this wire's own tables, for the eval build's memory
   *  soak test: `fns` handed to Rust, `refs` handed back from it, and
   *  cached `proxies`. */
  counts(): { fns: number; refs: number; proxies: number } {
    const refs = this.pinned.size + this.loose.size;
    const proxies = this.proxies.size + this.viewsByText.size;
    return { fns: this.fns.size, refs, proxies };
  }

  private proxy(text: string, tokenName?: string): object {
    let proxy = this.proxies.get(text);
    if (!proxy) {
      proxy = this.viewsByText.get(text)?.deref() ?? this.build(text, tokenName);
      this.proxies.set(text, proxy);
    }
    return proxy;
  }

  /** The object a capability's description makes. */
  private build(text: string, tokenName?: string): object {
    const description = JSON.parse(text) as Record<string, unknown>;
    const getter = description.getSettings;
    if (tokenName === 'i18n' && isRef(getter)) {
      this.ref(getter.$ref, 'getI18nSettings', getter.pinned === true);
    }
    // The annotation plugin's `finish()` ends a drawing: this one gets a name
    // of its own, so what is done for a signing is done for it alone.
    const { finish } = description;
    if (tokenName === 'signature' && isRef(finish)) {
      this.ref(finish.$ref, 'finishSigning', finish.pinned === true);
    }
    const capability = this.decode(description) as Record<string, Fn>;
    if (tokenName === 'i18n') {
      const { updateSettings, onSettingsChanged, registerLocale, addTranslations } = capability;
      capability.updateSettings = (changes) => updateSettings(this.i18nSettings(changes));
      capability.registerLocale = (locale) => registerLocale(literalLocales(locale));
      capability.addTranslations = (code, translations) =>
        addTranslations(code, literalLocales(translations));
      capability.onSettingsChanged = (listener, options) =>
        this.subscribeSettings((options as { signal?: AbortSignal } | undefined)?.signal, () => {
          const callback: Fn = (value) => {
            const event = value as SettingsChangedEvent<unknown>;
            return (listener as Fn)({
              ...event,
              settings: this.decodeI18nSettings(event.settings),
            });
          };
          this.i18nSettingsListeners.add(callback);
          return onSettingsChanged(callback) as Unsubscribe;
        });
    }
    if (tokenName === 'stamp' && this.stampFonts) {
      capability.createAsset = this.stampFonts(capability.createAsset);
    }
    if (tokenName === 'platform') {
      const { saveFile, pickFile } = capability;
      // Not read: the file crosses as itself, inside the user's click.
      capability.saveFile = (file, options) => saveFile(this.crossingFile(file), options);
      capability.pickFile = (options) => {
        this.picking = true;
        try {
          return pickFile(options);
        } finally {
          this.picking = false;
        }
      };
    }
    if (tokenName === 'form') {
      const { importValues } = capability;
      capability.importValues = (values, ...rest) => {
        let entries: unknown[];
        try {
          entries = importEntries(values);
        } catch (error) {
          // Upstream reads the map last, once the call isn't cancelled and the
          // fields are there: an empty import, which writes nothing, ends as
          // the call does before that.
          return (importValues([], ...rest) as Promise<unknown>).then(() => {
            throw error;
          });
        }
        return importValues(entries, ...rest);
      };
    }
    return capability;
  }

  /** A file JavaScript saves, held for whoever takes it (`fileOf`). */
  private crossingFile(file: unknown): unknown {
    if (file === null || typeof file !== 'object') return file;
    const { name = '', type = '' } = file as Partial<File>;
    return new Canonical({ $file: { name, type, bytes: { $host: this.bridge.hold(file) } } });
  }

  /** Files JavaScript picked for itself, by host id, until its promise answers them: also once the
   *  kernel is gone, when the bridge holds nothing any more. */
  private readonly picks = new Map<number, unknown>();

  holdPick(file: unknown): number {
    const id = this.bridge.hold(file);
    this.picks.set(id, file);
    return id;
  }

  /** The `File` a `{"$file"}` of the kernel's is: the one that was held for it, let go of here, or
   *  one made of its bytes. */
  private fileOf(file: { name: string; type: string; bytes: unknown }): unknown {
    const held = (file.bytes as { $host?: unknown }).$host as number;
    const bytes = this.picks.get(held) ?? this.decode(file.bytes);
    this.picks.delete(held);
    if (held !== undefined) this.bridge.release(held);
    if (!(bytes instanceof Uint8Array)) return bytes;
    return new File([bytes as BlobPart], file.name, { type: file.type });
  }

  private fnId(f: Fn): number {
    let id = this.fnIds.get(f);
    if (id === undefined) {
      id = this.nextFn++;
      this.fns.set(id, f);
      this.fnIds.set(f, id);
      this.unswept.add(id);
      this.queueSweep();
    }
    return id;
  }

  private queueSweep(): void {
    if (this.sweepQueued) return;
    this.sweepQueued = true;
    setTimeout(() => this.sweep(), 0);
  }

  /** Forget each function handed over since the last sweep that no Rust
   *  callback holds. The kernel makes its callbacks when a `$fn` arrives
   *  (`Harness::callback` in `crates/plugin-conformance/src/harness.rs`),
   *  and reads a value carrying one within the task it is handed over in
   *  (`encodeInFlight`), so a task later one it never made a callback
   *  from (an ignored config member, an error's member, an abort reason)
   *  will get no `release_js` either. An id still in flight waits for the
   *  next task; one the kernel cannot be asked about yet (it is being
   *  destroyed, and holds itself exclusively) waits for the next id handed
   *  over, or for `dispose`. */
  private sweep(): void {
    this.sweepQueued = false;
    if (this.dead || this.attached === undefined) return;
    const ids = this.unswept;
    this.unswept = new Set();
    let inFlight = false;
    for (const id of ids) {
      const fn = this.fns.get(id);
      if (!fn) continue;
      if (this.inFlight.has(id)) {
        this.unswept.add(id);
        inFlight = true;
        continue;
      }
      let held: boolean;
      try {
        held = this.attached.holds_js(String(id));
      } catch {
        this.unswept.add(id);
        continue;
      }
      if (held) continue;
      this.fns.delete(id);
      this.fnIds.delete(fn);
      this.sources.delete(id);
    }
    if (inFlight) this.queueSweep();
  }

  /** The function behind ref `id`, one per ref. `member` names it for the
   *  cache's rules and the rehydration table. An unpinned ref's function is
   *  released once it is collected; its id decoding again after that is a
   *  bug in whoever kept the text, and throws. A `reusable` ref is one the
   *  kernel names again while it lives (a stamp ghost's `preview`, one ref
   *  while the stamp is the same; its `"reusable": true` also keeps answer
   *  reuse from blanking it): decoded again once its function is collected
   *  and before its release has run, it gets a new function and that
   *  release is cancelled. After the release the kernel names it no more. */
  private ref(id: number, member: string, pinned: boolean, reusable = false): Fn {
    if (pinned) {
      let fn = this.pinned.get(id);
      if (!fn) {
        fn = (...args: unknown[]) => this.call(id, member, args);
        this.pinned.set(id, fn);
      }
      return fn;
    }
    const weak = this.loose.get(id);
    if (weak) {
      const live = weak.deref();
      if (live) return live;
      if (!reusable) {
        const error = new Error(`[core-wasm] ref ${id} decoded again after it was dropped`);
        console.error(error);
        throw error;
      }
      // Collected, its release still to run: the kernel holds the ref yet.
      const pending = this.looseTokens.get(id);
      if (pending) this.released.unregister(pending);
    }
    const fn = (...args: unknown[]) => this.call(id, member, args);
    const token = {};
    this.loose.set(id, new WeakRef(fn));
    this.looseTokens.set(id, token);
    this.released.register(fn, id, token);
    return fn;
  }

  private call(id: number, member: string, args: unknown[]): unknown {
    if (!SIGNS.has(member)) return this.send(id, member, args);
    try {
      return this.send(id, member, args);
    } catch (error) {
      // Upstream reads the input inside the promise, so what can't be read
      // (a getter that throws, an invalid `signedAt`) rejects there, as the
      // plugin's own error with the original one as its `cause`.
      const refused = Promise.reject(toPluginError('signature', error));
      return Object.assign(refused, { abort: () => {} });
    }
  }

  private send(id: number, member: string, args: unknown[]): unknown {
    if (CANCELLED_FIRST.has(member)) {
      const aborted = this.preAbortedSignArgs(args);
      if (aborted) return this.invoke(id, member, aborted);
    }
    // Only strings, finite numbers, booleans and `null`: no `PREPARE` entry
    // changes those, they hold no `Blob`, and their text is the key.
    if (!HELD_FIRST.has(member)) {
      const json = primitiveArgsJson(args);
      if (json !== undefined) return this.invoke(id, member, args, json);
    }
    // A command by its id: what it takes is between its caller and its `run`, so the command
    // gets the very files, not their bytes.
    if (member === 'execute' && typeof args[0] === 'string' && hasBlob(args)) {
      return this.executeWithFiles(id, member, args);
    }
    const prepared = HELD_FIRST.has(member)
      ? [new Canonical({ $host: this.bridge.hold(args[0]) }), ...args.slice(1)]
      : prepareArgs(member, args);
    return hasBlob(prepared)
      ? this.callWithBlobs(id, member, prepared)
      : this.invoke(id, member, prepared);
  }

  /** A command's call with files among its arguments: each crosses as a `$host`, which the
   *  command's context decodes to the same object, until the command is done. */
  private executeWithFiles(id: number, member: string, args: unknown[]): unknown {
    const held: number[] = [];
    const release = () => {
      for (const n of held.splice(0)) this.bridge.release(n);
    };
    const crossing = mapBlobs(args, (blob) => {
      const n = this.bridge.hold(blob);
      held.push(n);
      return new Canonical({ $host: n });
    }) as unknown[];
    try {
      const done = this.invoke(id, member, crossing) as Promise<unknown>;
      done.then(release, release);
      return done;
    } catch (error) {
      release();
      throw error;
    }
  }

  /** A call with a `Blob` among its arguments, made once `readBinarySources`
   *  has read them: a `Blob` has no synchronous read, and holding it as a
   *  `$host` gives Rust nothing it can read. Every member whose signature
   *  takes one answers a promise, so this changes when the call happens,
   *  not what it answers; one that answers anything else throws. */
  private callWithBlobs(
    id: number,
    member: string,
    args: unknown[],
  ): Promise<unknown> & { abort(reason?: unknown): void } {
    let inner: { abort(reason?: unknown): void } | undefined;
    let early: { reason: unknown } | undefined;
    let stopRead: (() => void) | undefined;
    const stopped =
      member === 'sign'
        ? new Promise<void>((resolve) => {
            stopRead = () => resolve();
          })
        : undefined;
    const signal = stopped ? this.signingSignal(args) : undefined;
    const abort = (reason?: unknown) => {
      if (inner) inner.abort(reason);
      else {
        if (!early || !stopped) early = { reason };
        stopRead?.();
      }
    };
    const onAbort = () => abort(signal?.reason);
    const detach = () => {
      stopRead = undefined;
      signal?.removeEventListener('abort', onAbort);
    };
    signal?.addEventListener('abort', onAbort, { once: true });
    if (signal?.aborted) onAbort();
    const read = early ? Promise.resolve(undefined) : readBinarySources(args);
    // A Blob read already in progress can finish later. The race observes
    // its rejection, and only its winner reaches the signing call.
    const ready = stopped ? Promise.race([stopped, read]) : read;
    const out = ready.then(
      (readArgs) => {
        detach();
        const projectedAbort = stopped ? early : undefined;
        const callArgs = projectedAbort
          ? this.abortedSignArgs(args, projectedAbort.reason)
          : (readArgs as unknown[]);
        const answer = this.invoke(id, member, callArgs);
        if (!isThenable(answer)) {
          const error = new Error(`[core-wasm] ${member} took a Blob but did not answer a promise`);
          console.error(error);
          throw error;
        }
        inner = answer as unknown as { abort(reason?: unknown): void };
        if (early && !projectedAbort) inner.abort(early.reason);
        return answer;
      },
      (error) => {
        detach();
        throw error;
      },
    ) as Promise<unknown> & { abort(reason?: unknown): void };
    out.abort = abort;
    return out;
  }

  private signingSignal(args: unknown[]): AbortSignal | undefined {
    const signal = (args[1] as { signal?: unknown } | undefined)?.signal;
    return isAbortSignal(signal) ? signal : undefined;
  }

  private preAbortedSignArgs(args: unknown[]): unknown[] | undefined {
    const signal = this.signingSignal(args);
    return signal?.aborted ? this.abortedSignArgs(args, signal.reason) : undefined;
  }

  /** `args` with each signal that has already aborted passed as
   *  `{ $signal: { aborted, reason } }`, which the plugin's harness reads
   *  (`aborted_signal`): the kernel runs a call's work up to its first engine
   *  call before `invoke` returns, so an abort sent after the call would come
   *  too late. The plugin refuses the call in its own order. */
  private preAbortedSignalArgs(args: unknown[]): unknown[] | undefined {
    let out: unknown[] | undefined;
    args.forEach((arg, index) => {
      if (!arg || typeof arg !== 'object') return;
      const { signal } = arg as { signal?: unknown };
      if (!isAbortSignal(signal) || !signal.aborted) return;
      out ??= [...args];
      out[index] = {
        ...arg,
        signal: abortedSignal(this.prepareAbortReason(signal.reason)?.value),
      };
    });
    return out;
  }

  /** A cancelled signing still checks permission for the field and certification. */
  private abortedSignArgs(args: unknown[], reason: unknown): unknown[] {
    const input = args[0] as { field?: unknown; certify?: unknown } | undefined;
    const preparedReason = this.prepareAbortReason(reason);
    return [
      { field: input?.field, certify: input?.certify },
      { signal: abortedSignal(preparedReason?.value) },
    ];
  }

  /** `json` is `args`' text when the caller already has it
   *  (`primitiveArgsJson`). */
  private invoke(id: number, member: string, args: unknown[], json?: string): unknown {
    const signals: AbortSignal[] = [];
    // Also check a signal that aborted while the Blob was being read.
    if (CANCELLED_FIRST.has(member)) args = this.preAbortedSignArgs(args) ?? args;
    else args = this.preAbortedSignalArgs(args) ?? args;
    // Most calls pass plain data, which needs no canonical copy.
    json ??= JSON.stringify(
      isPlainJson(args) ? args : this.encode(literalArgs(member, args), signals, member),
    );
    const key = `${id}:${json}`;
    this.sync();
    if (this.results.has(key)) return this.results.get(key);
    const changes = this.changes;
    const revision = this.resultsRevision;
    // Cache an answer only from a call that changed nothing: no change
    // notification, and no store revision moved during it.
    // Only a read's answer is kept: any other call runs every time.
    const unmoved = () =>
      READS.test(member) && this.changes === changes && this.resultsRevision === revision;
    const text = rusty(() => this.rust.invoke_ref(id, json));
    // The same text as the answer kept for these arguments: the same value,
    // with no parse. Only a returned value is kept, and identical text holds
    // the same ref ids, all still live.
    const kept = this.answers.get(key);
    if (kept !== undefined && kept.text === text && !MAKES_NEW.test(member)) {
      this.settle(member);
      if (unmoved()) this.results.set(key, kept.value);
      return kept.value;
    }
    const outcome = JSON.parse(text) as Outcome;
    // A real call, not a cache hit: the store may have deferred its change
    // notification (a dispatch from inside a change listener only sets
    // `pending`, `crates/epdf-kernel/src/store.rs:206-219`), so this can't
    // wait for `subscribe` to fire. It reads the store's revision instead,
    // and drops everything after a call that isn't a read.
    this.settle(member);
    if ('threw' in outcome) throw toError(outcome.threw, (v) => this.decode(v));
    if ('promise' in outcome) {
      // A locale loader returns only application data, including its translation keys.
      const promise = this.promise(
        outcome.promise,
        member === 'loadLocale'
          ? (value) => value
          : member === 'preparePrint'
            ? (value) => preparedPrint(this.decode(value), () => this.gone)
            : undefined,
      );
      for (const signal of signals) {
        if (signal.aborted) {
          promise.abort(signal.reason);
          continue;
        }
        // `{ once: true }` only drops the listener once the signal actually
        // fires; a call that never aborts would otherwise keep this closure
        // (and the signal) alive on `signal` for as long as the caller holds
        // it. Settling either way is the other half of "once": remove it
        // then too.
        const onAbort = () => promise.abort(signal.reason);
        signal.addEventListener('abort', onAbort, { once: true });
        const detach = () => signal.removeEventListener('abort', onAbort);
        promise.then(detach, detach);
      }
      return promise;
    }
    const returned = () => {
      if (member === 'getI18nSettings') return this.decodeI18nSettings(outcome.returned);
      if (!needsDecode(text)) return outcome.returned;
      return decodeAnswer(member, outcome.returned, (value) => this.decode(value));
    };
    if (MAKES_NEW.test(member)) return rehydrate(member, returned());
    // Compared with its ref ids blanked: some members describe what they
    // return with newly registered refs on every call (stage's
    // `listVisiblePages` does, for each page transform), and the refs the
    // last answer holds are still live and stand in the same places.
    const shape = text.includes('"$ref"') ? text.replace(REF_ID, '{"$ref":0}') : text;
    const last = this.answers.get(key);
    let value: unknown;
    let decoded = text;
    if (last?.shape === shape) {
      value = last.value;
      decoded = last.text;
      // Nothing decodes this answer's fresh refs, so nothing would ever
      // release them. One the kept answer holds too is still live.
      const kept = refIds(last.text);
      for (const id of refIds(text)) if (!kept.has(id)) this.rust.release_ref(id);
    } else {
      value = rehydrate(member, returned());
    }
    if (value !== undefined) {
      // A call that changed the store (`search.nextHit`, `link.activate`)
      // answers anew next time, even with nothing between.
      if (unmoved()) this.results.set(key, value);
      if (this.answers.size >= ANSWERS_KEPT) this.answers = new Map();
      this.answers.set(key, { shape, text: decoded, value });
    }
    return value;
  }

  /** The command context's markers (`epdf_plugin_commands::harness`). */
  private marker(kind: unknown, doc: string | null): unknown {
    type Token = { name: string };
    switch (kind) {
      case 'get':
        return (token: Token) => this.capability(token.name, doc);
      case 'tryGet':
        return (token: Token) => {
          try {
            return this.tryCapability(token.name, doc);
          } catch {
            return null;
          }
        };
      case 'core':
        return () => (this.getState() as { core: unknown }).core;
      default:
        throw new Error(`[core-wasm] unknown kernel marker ${String(kind)}`);
    }
  }

  private readonly hook: DecodeHook = (object, recur) => {
    if ('$host' in object || '$undefined' in object || '$bytes' in object || '$number' in object) {
      return undefined;
    }
    if (object.$file && typeof object.$file === 'object') {
      return { value: this.fileOf(object.$file as Parameters<Wire['fileOf']>[0]) };
    }
    if (object.$snapshot)
      return { value: this.snapshot(recur(object.$snapshot) as Record<string, unknown>) };
    if (isRef(object)) {
      return {
        value: this.ref(object.$ref, '', object.pinned === true, object.reusable === true),
      };
    }
    // A function the app handed over, in settings read back: itself, so that
    // a copy of them passed to `updateSettings()` still holds it.
    if (typeof object.$fn === 'string' && object.$fn.startsWith('js:')) {
      const fn = this.fns.get(Number(object.$fn.slice(3)));
      if (fn) return { value: fn };
    }
    if (typeof object.$promise === 'number') return { value: this.promise(object.$promise) };
    if ('$kernel' in object) {
      return { value: this.marker(object.$kernel, (object.doc as string | null) ?? null) };
    }
    if (Array.isArray(object.$set)) return { value: new Set(object.$set.map(recur)) };
    if (Array.isArray(object.$map)) {
      return {
        value: new Map(
          (object.$map as [unknown, unknown][]).map(([k, v]) => [recur(k), recur(v)] as const),
        ),
      };
    }
    if (object.$signal && typeof object.$signal === 'object') {
      const controller = new AbortController();
      if ((object.$signal as { aborted?: boolean }).aborted) controller.abort();
      return { value: controller.signal };
    }
    // An object with refs among its members: each becomes a function named
    // after its member.
    const members = Object.entries(object);
    if (!members.some(([, member]) => isRef(member))) return undefined;
    const out: Record<string, unknown> = {};
    for (const [key, member] of members) {
      const live = isRef(member)
        ? this.ref(member.$ref, key, member.pinned === true, member.reusable === true)
        : recur(member);
      if (live !== undefined) put(out, unescapeKey(key), live);
    }
    shareHits(out);
    return { value: out };
  };
}

/** Search's members that answer one hit. */
const ONE_HIT = ['getActiveHit', 'nextHit', 'previousHit', 'goToHit'] as const;

/**
 * Search's one-hit answers as the matching entry of `listHits` for the hit's
 * page, as the TypeScript plugin answers them: the same object. Each answer
 * crosses as its own JSON, so without this the active hit is a copy, and
 * `SearchLayer`'s `hit === active` never matches. `listHits` is a read, so
 * its answer comes from the cache until the store changes.
 */
function shareHits(capability: Record<string, unknown>): void {
  const listHits = capability.listHits;
  if (typeof listHits !== 'function' || typeof capability.getActiveHit !== 'function') return;
  type Hit = { page: unknown; start: number };
  for (const name of ONE_HIT) {
    const one = capability[name];
    if (typeof one !== 'function') continue;
    capability[name] = (...args: unknown[]) => {
      const hit = one(...args) as Hit | null;
      if (!hit) return hit;
      const listed = (listHits({ page: hit.page }) as readonly Hit[]).find(
        (other) => other.start === hit.start,
      );
      return listed ?? hit;
    };
  }
}
