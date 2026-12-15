/**
 * `doc.sync` through the Rust kernel: the browser wrapper of opt-in
 * annotation sync. The kernel opens each document with the engine options
 * `documents.open` passes (`sync: true`, `annotationNamePrefix`), and the
 * five members here reach the document's engine handle through the
 * kernel's engine contract (`DocumentHandle::call` with `sync.apply`,
 * `sync.snapshot`, `sync.keyOf`, `sync.refOf`, and `on_sync_change`), so a
 * change crosses the kernel as canonical JSON with its resources as
 * `$bytes`, as on the native wrappers.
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
  type SyncApplyOptions,
  type SyncChangeHandler,
} from '@embedpdf/engine-core/runtime';
import type { Kernel } from '@embedpdf/core';

import { kernelWire } from './kernel';
import { toError } from './proxy';

/** A call's answer. `abort` rejects it with an `AbortError`; a call still in
 *  the engine's queue then never runs. Once the call has settled it does
 *  nothing. */
export type AbortableCall<T> = Promise<T> & { abort(reason?: unknown): void };

/** `doc.sync` of one document the kernel holds. */
export interface KernelDocumentSync {
  /** `handler` gets the records of each local write from now on, until the
   *  document closes; returns a stop function. Throws `Conflict` (reason `sync-disabled`) for a
   *  document opened without sync. What `handler` throws or rejects with is thrown again where
   *  nothing catches it: the write stands, and the other handlers get the change. */
  onChange(handler: SyncChangeHandler): () => void;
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
  apply(
    change: SyncChange | SyncSnapshot,
    options?: SyncApplyOptions,
  ): AbortableCall<SyncApplyResult>;
  /** Everything that differs from the file as opened. */
  snapshot(): AbortableCall<SyncSnapshot>;
  /** The key of the annotation `ref` names, or `null`. */
  keyOf(ref: AnnotationRef): AbortableCall<SyncKey | null>;
  /** The annotation the document shows under `key`, or `null`. */
  refOf(key: SyncKey): AbortableCall<AnnotationRef | null>;
}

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
const IDENTITY = [
  'userId',
  'displayName',
  'email',
  'title',
  'organization',
  'organizationalUnit',
  'groupId',
];
const ORIGIN = ['sessionId', 'at', 'serverSequence'];

/** The members of `object` named in `names`, each read once by name, so one
 *  that is inherited or not enumerable is there too. An `undefined` one is
 *  left out. */
function pick(object: object, names: readonly string[]): Record<string, unknown> {
  const out: Record<string, unknown> = {};
  for (const name of names) {
    const value = (object as Record<string, unknown>)[name];
    if (value !== undefined) out[name] = value;
  }
  return out;
}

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

/** `doc.sync` of document `documentId` in `kernel` (built by `createKernel`). */
export function documentSync(kernel: Kernel, documentId: string): KernelDocumentSync {
  const wire = kernelWire(kernel);
  const decodeText = (text: unknown) => wire.decode(JSON.parse(String(text)));
  const call = <T>(member: string, args: unknown[]): AbortableCall<T> => {
    let id: number;
    try {
      id = wire.rust.sync_call(documentId, member, JSON.stringify(wire.encode(args)));
    } catch (error) {
      return refused(toError(error, (v) => wire.decode(v)));
    }
    return wire.promise(id) as AbortableCall<T>;
  };
  return {
    onChange(handler) {
      let id: number;
      try {
        id = wire.rust.sync_on_change(documentId, (text) => {
          // A change that doesn't decode is the bridge's failure and goes to
          // the console (`sync_on_change`); only the handler's own are
          // reported as the app's.
          const change = decodeText(text) as SyncChange;
          try {
            const answer: unknown = handler(change);
            if (isThenable(answer)) answer.then(undefined, report);
          } catch (error) {
            report(error);
          }
        });
      } catch (error) {
        throw toError(error, (v) => wire.decode(v));
      }
      let live = true;
      return () => {
        if (!live) return;
        live = false;
        wire.rust.unsubscribe(id);
      };
    },
    apply(change, options) {
      let args: unknown[];
      try {
        args = options === undefined ? [change] : [change, plainOptions(options)];
      } catch (error) {
        return refused(error);
      }
      return call<SyncApplyResult>('sync.apply', args);
    },
    snapshot: () => call<SyncSnapshot>('sync.snapshot', []),
    keyOf: (ref) => call<SyncKey | null>('sync.keyOf', [ref]),
    refOf: (key) => call<AnnotationRef | null>('sync.refOf', [key]),
  };
}
