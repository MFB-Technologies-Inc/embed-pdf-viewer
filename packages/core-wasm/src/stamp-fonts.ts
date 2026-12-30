/**
 * The stamp plugin's `fonts` setting (`packages/plugin/stamp/src/services/asset-engine.ts`,
 * `registerFont`), which the Rust plugin has no member for: a typed mark's font is registered on
 * the engine here, before the call that writes the mark crosses. The fonts are the ones
 * `stampPlugin` was given; `updateSettings({ fonts })` changes nothing, and `getSettings()` lists
 * none.
 */
import type { Engine } from '@embedpdf/core';
import { toPluginError } from '@embedpdf/core';
import { isLocalEngine } from '@embedpdf/engine-core/runtime';
import type { CreateAssetInput, StampFont } from '@embedpdf/plugin-stamp';

type CreateAsset = (input: unknown, options?: unknown) => unknown;

/** Settles once `signal` aborts. `forget` ends the wait. */
function abortOf(signal: AbortSignal | undefined): { aborted: Promise<void>; forget(): void } {
  let forget = () => {};
  const aborted = new Promise<void>((resolve) => {
    if (!signal) return;
    const heard = () => resolve();
    signal.addEventListener('abort', heard, { once: true });
    forget = () => signal.removeEventListener('abort', heard);
  });
  return { aborted, forget };
}

/** `createAsset` that registers the font its mark names first, when it is one of `fonts`. */
export function withStampFonts(engine: Engine, fonts: readonly StampFont[]) {
  /** Each font read and registered once; a failed read is tried again. */
  const registered = new Map<string, Promise<void>>();
  const register = (font: StampFont): Promise<void> => {
    let registering = registered.get(font.key);
    if (!registering) {
      registering = (async () => {
        const data = await font.load();
        if (isLocalEngine(engine)) await engine.fonts.register({ key: font.key, data });
      })();
      registered.set(font.key, registering);
      registering.catch(() => registered.delete(font.key));
    }
    return registering;
  };

  return (createAsset: CreateAsset): CreateAsset =>
    (input, options) => {
      const { mark, source } = (input ?? {}) as Partial<CreateAssetInput>;
      const signal = (options as { signal?: AbortSignal } | undefined)?.signal;
      const font =
        mark?.kind === 'text' && source === undefined
          ? fonts.find((each) => each.key === mark.fontFamily)
          : undefined;
      // An engine that isn't local writes no mark: the plugin says why.
      if (!font || signal?.aborted || !isLocalEngine(engine)) return createAsset(input, options);
      return (async () => {
        const { aborted, forget } = abortOf(signal);
        try {
          await Promise.race([register(font), aborted]);
        } catch (error) {
          throw toPluginError('stamp', error);
        } finally {
          forget();
        }
        // Cancelled while the font loaded, this rejects as a cancelled call does.
        return createAsset(input, options);
      })();
    };
}
