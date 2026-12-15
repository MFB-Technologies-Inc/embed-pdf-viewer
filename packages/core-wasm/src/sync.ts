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
   *  document opened without sync. */
  onChange(handler: SyncChangeHandler): () => void;
  /**
   * Records from another copy of the file, applied in one write.
   *
   * With `options.author` each record is checked against that person's
   * scope. With the member left out the records are trusted: they are
   * written as they are, with the attribution they carry, as a restore does.
   * An `author` that is there but `undefined` or `null` is refused
   * (`InvalidArg`), so a lookup that found nobody can't grant that trust.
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
          void handler(decodeText(text) as SyncChange);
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
      // Checked here because `encode` leaves an `undefined` member out, which
      // would make it the trusted restore.
      if (options !== undefined && 'author' in options && !options.author) {
        return refused(new EngineError(EngineErrorCode.InvalidArg, 'missing sync author'));
      }
      return call<SyncApplyResult>(
        'sync.apply',
        options === undefined ? [change] : [change, options],
      );
    },
    snapshot: () => call<SyncSnapshot>('sync.snapshot', []),
    keyOf: (ref) => call<SyncKey | null>('sync.keyOf', [ref]),
    refOf: (key) => call<AnnotationRef | null>('sync.refOf', [key]),
  };
}
