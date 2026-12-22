/**
 * `doc.sync` through the Rust kernel: the browser wrapper of annotation sync.
 * The kernel opens each document with the engine options `documents.open`
 * passes (`sync: 'client' | 'server'`, `annotationNamePrefix`,
 * `syncStorage`), and the members here reach the document's engine handle
 * through the kernel's engine contract (`DocumentHandle::call` with
 * `sync.apply`, `sync.snapshot`, `sync.keyOf`, `sync.refOf`, `sync.pending`,
 * `sync.answer`, `sync.recovery.*`, and `on_sync_change`,
 * `on_sync_pending`), so a change crosses the kernel as canonical JSON with
 * its resources as `$bytes`, as on the native wrappers.
 *
 * The viewer's own `sync` setting may be a connection (`clientSync(connect)`,
 * `serverSync(connect)` of `@embedpdf/core`). [`syncSetting`] is how one
 * crosses: the Rust kernel calls `connect` before the document's plugins
 * exist, with a view whose handlers it waits for when the document closes
 * (`crates/epdf-web/src/sync.rs`).
 */
import type {
  AnnotationRef,
  SyncApplyResult,
  SyncChange,
  SyncKey,
  SyncSnapshot,
} from '@embedpdf/engine-core';
import {
  assertAnnotationNamePrefix,
  EngineError,
  EngineErrorCode,
  type SyncAnswer,
  type SyncApplyOptions,
  type SyncApplyOrigin,
  type SyncChangeHandler,
  type SyncPendingHandler,
  type SyncRecovery,
  type SyncSubmission,
} from '@embedpdf/engine-core/runtime';
import type { Kernel } from '@embedpdf/core';

import { kernelWire } from './kernel';
import { toError } from './proxy';
import { IDENTITY, pick } from './rehydrate';

/** A call's answer. `abort` rejects it with an `AbortError`; a call still in
 *  the engine's queue then never runs. Once the call has settled it does
 *  nothing. */
export type AbortableCall<T> = Promise<T> & { abort(reason?: unknown): void };

/** What every order's `doc.sync` has. */
interface KernelSyncView {
  /** Everything that differs from the file as opened. In server order only
   *  confirmed rows. */
  snapshot(): AbortableCall<SyncSnapshot>;
  /** The key of the annotation `ref` names, or `null`. */
  keyOf(ref: AnnotationRef): AbortableCall<SyncKey | null>;
  /** The annotation the document shows under `key`, or `null`. */
  refOf(key: SyncKey): AbortableCall<AnnotationRef | null>;
}

/**
 * Records from another copy of the file, applied in one write.
 *
 * With `options.author` each record is checked against that person's
 * scope. With the member left out the records are trusted: they are
 * written as they are, with the attribution they carry, as a restore does.
 * An `author` that is there but `undefined`, `null` or no object is
 * refused (`InvalidArg`), so a lookup that found nobody can't grant that
 * trust. The members of `options` and of the author are read by name, once,
 * as the call is made: an inherited or non-enumerable one counts.
 */
type Apply = (
  change: SyncChange | SyncSnapshot,
  options?: SyncApplyOptions,
) => AbortableCall<SyncApplyResult>;

/** A document opened without sync: every call is refused as
 *  `sync-disabled`. */
export interface KernelDisabledDocumentSync extends KernelSyncView {
  readonly order: null;
  apply: Apply;
}

/** `doc.sync` of a client-order document. */
export interface KernelClientDocumentSync extends KernelSyncView {
  readonly order: 'client';
  /** `handler` gets the records of each local write from now on, until the
   *  document closes; returns a stop function. Throws `Conflict` (reason `sync-disabled`) for a
   *  document opened without sync. What `handler` throws or rejects with is thrown again where
   *  nothing catches it: the write stands, and the other handlers get the change. */
  onChange(handler: SyncChangeHandler): () => void;
  apply: Apply;
}

/** `SyncRecovery`: storage status and retry of a server-order document
 *  opened with `syncStorage`. Its members read the engine's each time. */
export interface KernelSyncRecovery {
  readonly state: SyncRecovery['state'];
  readonly canRetry: boolean;
  readonly canDownloadCopy: boolean;
  downloadCopy(): AbortableCall<Uint8Array>;
  onFailure(handler: (outcome: 'aborted' | 'unknown') => void | PromiseLike<void>): () => void;
  retry(): AbortableCall<void>;
}

/** `doc.sync` of a server-order document. */
export interface KernelServerDocumentSync extends KernelSyncView {
  readonly order: 'server';
  /** Storage status and retry for this open, or `null` without `syncStorage`. */
  readonly recovery: KernelSyncRecovery | null;
  apply(
    change: SyncChange | SyncSnapshot,
    options?: { readonly origin?: SyncApplyOrigin; readonly author?: never },
  ): AbortableCall<SyncApplyResult>;
  /** `handler` is called after each local submission commits, and once soon
   *  after it is added when one already waits; returns a stop function. A
   *  handler's failure is reported as `onChange`'s is. */
  onPending(handler: SyncPendingHandler): () => void;
  /** The submissions not yet answered, in commit order. */
  pending(): AbortableCall<readonly SyncSubmission[]>;
  /** Settle every key of one submission together. */
  answer(answer: SyncAnswer): AbortableCall<'settled' | 'ignored'>;
}

/** `doc.sync` of one document the kernel holds. Narrow by `order`; a member
 *  of the other order, called from JavaScript, is refused as the engine
 *  refuses it (`Conflict`, reason `wrong-sync-order` or `sync-disabled`). */
export type KernelDocumentSync =
  | KernelDisabledDocumentSync
  | KernelClientDocumentSync
  | KernelServerDocumentSync;

/** A call refused before it started. */
const refused = <T>(error: unknown): AbortableCall<T> =>
  Object.assign(Promise.reject<T>(error), { abort: () => {} });

const isThenable = (value: unknown): value is PromiseLike<unknown> =>
  typeof (value as PromiseLike<unknown> | null | undefined)?.then === 'function';

/**
 * A handler's failure, thrown where nothing can catch it (`report` in
 * `LocalDocumentSync.ts`): the write stands and the other handlers still get
 * the change, and the app's own error reporting hears of it.
 */
const report = (error: unknown): void =>
  queueMicrotask(() => {
    throw error;
  });

const AUTHOR = ['identity', 'scope', 'namePrefix'];
const ORIGIN = ['sessionId', 'at', 'serverSequence'];

/** Throw what `structuredClone` throws for an own member of `object` it
 *  can't copy, as upstream's copy of the author does. The members in
 *  `names` are read by `pick`, and not again here. */
function assertCloneable(object: object, names: readonly string[]): void {
  for (const name of Object.keys(object)) {
    if (!names.includes(name)) structuredClone((object as Record<string, unknown>)[name]);
  }
}

/**
 * `author` as plain data: every member an author has, or a throw. The wire
 * copies own enumerable members only, so one it lost would reach the engine
 * as left out: no `namePrefix` is no name check, no `author` a trusted
 * restore. Upstream's `structuredClone(author)` loses a member that is
 * inherited or not enumerable too; here it counts.
 */
function plainAuthor(author: unknown): Record<string, unknown> {
  if (!author) throw new EngineError(EngineErrorCode.InvalidArg, 'missing sync author');
  if (typeof author !== 'object') {
    throw new EngineError(EngineErrorCode.InvalidArg, 'a sync author must be an object');
  }
  assertCloneable(author, AUTHOR);
  const plain = pick(author, AUTHOR);
  // Checked here: an object that reads as one of the wire's own marks, as
  // `{ $undefined: true }` does, would arrive as no prefix.
  assertAnnotationNamePrefix(plain.namePrefix as string | undefined);
  const { identity, scope } = plain;
  if (typeof identity === 'object' && identity !== null) {
    assertCloneable(identity, IDENTITY);
    plain.identity = pick(identity, IDENTITY);
  }
  if (Array.isArray(scope)) {
    plain.scope = Array.from({ length: scope.length }, (_, index) => scope[index] as unknown);
  }
  return structuredClone(plain);
}

/** The options of an apply as plain data, each member read once. Only
 *  options without an `author` member are a trusted restore. */
function plainOptions(options: SyncApplyOptions): Record<string, unknown> {
  const plain: Record<string, unknown> = {};
  if ('author' in options) plain.author = plainAuthor(options.author);
  const origin: unknown = options.origin;
  if (origin !== undefined) {
    plain.origin = typeof origin === 'object' && origin !== null ? pick(origin, ORIGIN) : origin;
  }
  return plain;
}

/** The readable members of `doc.sync.recovery`, as the kernel reads them. */
interface RecoveryState {
  state: SyncRecovery['state'];
  canRetry: boolean;
  canDownloadCopy: boolean;
}

/** How a `doc.sync` view reaches the engine: by document id through the
 *  kernel's exports ([`documentSync`]), or through the refs of a
 *  connection's view ([`connectionSync`]). `call` takes a member path under
 *  `doc.sync` (`apply`, `recovery.retry`). */
interface SyncRoute {
  order(): 'client' | 'server' | null;
  call<T>(member: string, args: unknown[]): AbortableCall<T>;
  onChange(handler: SyncChangeHandler): () => void;
  onPending(handler: SyncPendingHandler): () => void;
  recovery(): RecoveryState | null;
  onFailure(handler: (outcome: 'aborted' | 'unknown') => void | PromiseLike<void>): () => void;
}

/** A stop function that does something once. */
function once(stop: () => void): () => void {
  let live = true;
  return () => {
    if (!live) return;
    live = false;
    stop();
  };
}

/** `doc.sync` over `route`, every order's members on one object. */
function syncView(route: SyncRoute): KernelDocumentSync {
  let recovery: KernelSyncRecovery | undefined;
  const recoveryObject = (): KernelSyncRecovery => {
    const closed = { state: 'closed', canRetry: false, canDownloadCopy: false } as const;
    // Once its document is gone, upstream's reads `closed`: so does this.
    const read = (): RecoveryState => {
      try {
        return route.recovery() ?? closed;
      } catch (error) {
        if ((error as { code?: unknown }).code === 'not-found') return closed;
        throw error;
      }
    };
    return Object.freeze({
      get state() {
        return read().state;
      },
      get canRetry() {
        return read().canRetry;
      },
      get canDownloadCopy() {
        return read().canDownloadCopy;
      },
      downloadCopy: () => route.call<Uint8Array>('recovery.downloadCopy', []),
      onFailure: (handler: Parameters<KernelSyncRecovery['onFailure']>[0]) =>
        route.onFailure(handler),
      retry: () => route.call<void>('recovery.retry', []),
    });
  };
  const view = {
    get order() {
      return route.order();
    },
    get recovery() {
      if (recovery) return recovery;
      if (route.recovery() === null) return null;
      return (recovery = recoveryObject());
    },
    snapshot: () => route.call<SyncSnapshot>('snapshot', []),
    keyOf: (ref: AnnotationRef) => route.call<SyncKey | null>('keyOf', [ref]),
    refOf: (key: SyncKey) => route.call<AnnotationRef | null>('refOf', [key]),
    apply(change: SyncChange | SyncSnapshot, options?: SyncApplyOptions) {
      let args: unknown[];
      try {
        args = options === undefined ? [change] : [change, plainOptions(options)];
      } catch (error) {
        return refused<SyncApplyResult>(error);
      }
      return route.call<SyncApplyResult>('apply', args);
    },
    onChange: (handler: SyncChangeHandler) => route.onChange(handler),
    onPending: (handler: SyncPendingHandler) => route.onPending(handler),
    pending: () => route.call<readonly SyncSubmission[]>('pending', []),
    answer: (answer: SyncAnswer) => route.call<'settled' | 'ignored'>('answer', [answer]),
  };
  return view as unknown as KernelDocumentSync;
}

/** An app handler, as `documentSync` calls it: what it throws or rejects
 *  with is reported (`report`), and the write stands. */
function reporting<A extends unknown[]>(handler: (...args: A) => unknown): (...args: A) => void {
  return (...args) => {
    try {
      const answer: unknown = handler(...args);
      if (isThenable(answer)) answer.then(undefined, report);
    } catch (error) {
      report(error);
    }
  };
}

/** `doc.sync` of document `documentId` in `kernel` (built by `createKernel`).
 *  `order` is read each time; for a document that is not open it throws as
 *  the calls refuse (`not-ready`, `not-found`). */
export function documentSync(kernel: Kernel, documentId: string): KernelDocumentSync {
  const wire = kernelWire(kernel);
  const decode = (v: unknown) => wire.decode(v);
  const decodeText = (text: unknown) => wire.decode(JSON.parse(String(text)));
  /** A subscription export, its refusal as the error, its id as the stop. */
  const listen = (subscribe: () => number): (() => void) => {
    let id: number;
    try {
      id = subscribe();
    } catch (error) {
      throw toError(error, decode);
    }
    return once(() => wire.rust.unsubscribe(id));
  };
  return syncView({
    order() {
      try {
        return (wire.rust.sync_order(documentId) ?? null) as 'client' | 'server' | null;
      } catch (error) {
        throw toError(error, decode);
      }
    },
    call<T>(member: string, args: unknown[]) {
      let id: number;
      try {
        id = wire.rust.sync_call(documentId, `sync.${member}`, JSON.stringify(wire.encode(args)));
      } catch (error) {
        return refused<T>(toError(error, decode));
      }
      return wire.promise(id) as AbortableCall<T>;
    },
    onChange(handler) {
      const deliver = reporting(handler);
      return listen(() =>
        wire.rust.sync_on_change(documentId, (text) => {
          // A change that doesn't decode is the bridge's failure and goes to
          // the console (`sync_on_change`); only the handler's own are
          // reported as the app's.
          deliver(decodeText(text) as SyncChange);
        }),
      );
    },
    onPending(handler) {
      const deliver = reporting(handler);
      return listen(() => wire.rust.sync_on_pending(documentId, () => deliver()));
    },
    recovery() {
      try {
        return JSON.parse(wire.rust.sync_recovery(documentId)) as RecoveryState | null;
      } catch (error) {
        throw toError(error, decode);
      }
    },
    onFailure(handler) {
      const deliver = reporting(handler);
      return listen(() =>
        wire.rust.sync_recovery_on_failure(documentId, (outcome) =>
          deliver(outcome as 'aborted' | 'unknown'),
        ),
      );
    },
  });
}

// ── the viewer's connection ──────────────────────────────────────────────────

/** A connection's view as the Rust kernel hands it to `connect`: each member
 *  a function over one of its refs (`crates/epdf-web/src/sync.rs`). */
interface RefView {
  order: 'client' | 'server';
  snapshot(): AbortableCall<unknown>;
  keyOf(ref: unknown): AbortableCall<unknown>;
  refOf(key: unknown): AbortableCall<unknown>;
  apply(change: unknown, options?: unknown): AbortableCall<unknown>;
  onChange?(handler: SyncChangeHandler): () => void;
  onPending?(handler: SyncPendingHandler): () => void;
  pending?(): AbortableCall<unknown>;
  answer?(answer: unknown): AbortableCall<unknown>;
  recovery?(): RecoveryState | null;
  retry?(): AbortableCall<unknown>;
  downloadCopy?(): AbortableCall<unknown>;
  onFailure?(handler: (outcome: 'aborted' | 'unknown') => unknown): () => void;
}

/** The document the Rust kernel connects: `{id, aborted, onAbort, sync}`. */
interface RefDocument {
  id: string;
  aborted: boolean;
  onAbort(listener: () => void): void;
  sync: RefView;
}

/** A member the view of this order lacks: refused as the engine refuses it. */
function wrongOrder(actual: 'client' | 'server', expected: 'client' | 'server'): EngineError {
  return new EngineError(
    EngineErrorCode.Conflict,
    `sync: this operation requires ${expected} ordering`,
    { details: { reason: 'wrong-sync-order', expected, actual } },
  );
}

/** `doc.sync` of a connection's view. Handlers go to the kernel as they are:
 *  it reports what they throw and waits for what they return at close. */
function connectionSync(raw: RefView): KernelDocumentSync {
  const { order } = raw;
  const member = <K extends keyof RefView>(name: K, expected: 'client' | 'server') => {
    const fn = raw[name];
    if (typeof fn !== 'function') throw wrongOrder(order, expected);
    return fn as NonNullable<RefView[K]>;
  };
  const calls: Record<string, [keyof RefView, 'client' | 'server' | null]> = {
    snapshot: ['snapshot', null],
    keyOf: ['keyOf', null],
    refOf: ['refOf', null],
    apply: ['apply', null],
    pending: ['pending', 'server'],
    answer: ['answer', 'server'],
    'recovery.retry': ['retry', 'server'],
    'recovery.downloadCopy': ['downloadCopy', 'server'],
  };
  return syncView({
    order: () => order,
    call<T>(name: string, args: unknown[]) {
      const [key, expected] = calls[name];
      try {
        const fn = member(key, expected ?? order) as (...a: unknown[]) => AbortableCall<T>;
        return fn(...args);
      } catch (error) {
        return refused<T>(error);
      }
    },
    onChange: (handler) => once(member('onChange', 'client')(handler)),
    onPending: (handler) => once(member('onPending', 'server')(handler)),
    recovery: () => (raw.recovery ? raw.recovery() : null),
    // The engine's listener here is the kernel's, which can't report what the
    // app's handler throws or rejects with: reported here, as `documentSync`
    // and upstream's storage binding report it.
    onFailure: (handler) => once(member('onFailure', 'server')(reporting(handler))),
  });
}

/** What `connect` returns, checked as upstream's `accept` checks it. */
function accepted(result: unknown): unknown {
  if (result !== undefined && typeof result !== 'function') {
    throw new TypeError('A sync connection must return a cleanup function or nothing');
  }
  return result;
}

type AppConnect = (document: {
  id: string;
  signal: AbortSignal;
  sync: KernelDocumentSync;
}) => unknown;

/** Call the app's `connect` with the document as `SyncDocument`: its signal
 *  aborts once the kernel's does. */
function connectWith(connect: AppConnect, document: RefDocument): unknown {
  const controller = new AbortController();
  if (document.aborted) controller.abort();
  else document.onAbort(() => controller.abort());
  const result = connect({
    id: document.id,
    signal: controller.signal,
    sync: connectionSync(document.sync),
  });
  return isThenable(result) ? Promise.resolve(result).then(accepted) : accepted(result);
}

/** One pin per connection object, for as long as the object lives. */
const pins = new WeakMap<object, () => unknown>();
/** Each pin's connection object, for the settings read back (`appSync`). */
const owners = new WeakMap<() => unknown, object>();

/**
 * The viewer's `sync` (or a document's) as it crosses into the Rust kernel.
 * A connection, `{ order, connect }`, becomes `{ order, pin }`: the pin is one
 * function per connection object, so the same object (a framework's
 * `createSyncFollower()` connection, given again at every render) is the same
 * setting, and no change. The kernel calls the pin as a document starts to
 * open, and gets the `connect` the connection has then (`syncAtOpen`). An
 * order, `null`, and anything else cross as they are.
 */
export function syncSetting(sync: unknown): unknown {
  if (sync === null || typeof sync !== 'object' || !('connect' in sync)) return sync;
  const { order } = sync as { order?: unknown };
  if (order !== 'client' && order !== 'server') return sync;
  let pin = pins.get(sync);
  if (!pin) {
    const connection = sync as { readonly connect: AppConnect };
    pin = () => {
      const connect = connection.connect;
      return (document: RefDocument) => connectWith(connect, document);
    };
    pins.set(sync, pin);
    owners.set(pin, sync);
  }
  return { order, pin };
}

/**
 * The viewer's settings as the app reads them: a `sync` the kernel gives
 * back as `{ order, pin }` (`JsConnections::app_setting` in
 * `crates/epdf-web/src/sync.rs`) is the connection object it crossed from,
 * as upstream's `getSettings().sync` is the value the app passed. `settings`
 * is a decoded copy of the kernel's, changed in place.
 */
export function appSync<T>(settings: T): T {
  const sync = (settings as { sync?: unknown } | null)?.sync as { pin?: unknown } | undefined;
  if (sync === null || typeof sync !== 'object' || typeof sync.pin !== 'function') return settings;
  const owner = owners.get(sync.pin as () => unknown);
  if (owner) (settings as { sync?: unknown }).sync = owner;
  return settings;
}
