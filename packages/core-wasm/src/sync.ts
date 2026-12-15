/**
 * `doc.sync` through the Rust kernel: the browser wrapper of opt-in
 * annotation sync. The kernel opens each document with the engine options
 * `documents.open` passes (`sync: true`, `annotationNamePrefix`), and the
 * five members here reach the document's engine handle through the
 * kernel's engine contract (`DocumentHandle::call` with `sync.apply`,
 * `sync.snapshot`, `sync.keyOf`, `sync.refOf`, and `on_sync_change`), so a
 * change crosses the kernel as canonical JSON with its resources as
 * `$bytes`, as on the native wrappers.
 *
 * The calls answer plain promises: a sync call through the kernel can't be
 * aborted from here.
 */
import type {
  AnnotationRef,
  SyncApplyResult,
  SyncChange,
  SyncKey,
  SyncSnapshot,
} from '@embedpdf/engine-core';
import type { SyncApplyOptions, SyncChangeHandler } from '@embedpdf/engine-core/runtime';
import type { Kernel } from '@embedpdf/core';

import { kernelWire } from './kernel';
import { toError } from './proxy';

/** `doc.sync` of one document the kernel holds. */
export interface KernelDocumentSync {
  /** `handler` gets the records of each local write from now on; returns a
   *  stop function. Throws `Conflict` (reason `sync-disabled`) for a
   *  document opened without sync. */
  onChange(handler: SyncChangeHandler): () => void;
  /** Records from another copy of the file, applied in one write. */
  apply(change: SyncChange | SyncSnapshot, options?: SyncApplyOptions): Promise<SyncApplyResult>;
  /** Everything that differs from the file as opened. */
  snapshot(): Promise<SyncSnapshot>;
  /** The key of the annotation `ref` names, or `null`. */
  keyOf(ref: AnnotationRef): Promise<SyncKey | null>;
  /** The annotation the document shows under `key`, or `null`. */
  refOf(key: SyncKey): Promise<AnnotationRef | null>;
}

/** `doc.sync` of document `documentId` in `kernel` (built by `createKernel`). */
export function documentSync(kernel: Kernel, documentId: string): KernelDocumentSync {
  const wire = kernelWire(kernel);
  const decodeText = (text: unknown) => wire.decode(JSON.parse(String(text)));
  const call = <T>(member: string, args: unknown[]): Promise<T> => {
    let started: Promise<unknown>;
    try {
      started = wire.rust.sync_call(documentId, member, JSON.stringify(wire.encode(args)));
    } catch (error) {
      return Promise.reject(toError(error, (v) => wire.decode(v)));
    }
    return started.then(
      (text) => decodeText(text) as T,
      (error: unknown) => {
        throw toError(error, (v) => wire.decode(v));
      },
    );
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
    apply: (change, options) =>
      call<SyncApplyResult>('sync.apply', options === undefined ? [change] : [change, options]),
    snapshot: () => call<SyncSnapshot>('sync.snapshot', []),
    keyOf: (ref) => call<SyncKey | null>('sync.keyOf', [ref]),
    refOf: (key) => call<AnnotationRef | null>('sync.refOf', [key]),
  };
}
