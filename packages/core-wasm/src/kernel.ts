/**
 * `@embedpdf/core`'s `Kernel` over `WasmKernel`: the Rust kernel and the Rust
 * plugins, built from the descriptors `./plugins` makes.
 *
 * A plugin without `$rust` is a TypeScript `PluginDef`. One that only has
 * `id`, `scope`, `requires`, `optional` and `init` (and `token`) runs here.
 * A workspace plugin's `init(ctx)` runs inside `start()`, after the Rust
 * plugins start, awaited, and a failure fails `start()`; a document
 * plugin's runs once per opened document. Its context answers the same
 * capability proxies `capability` does; `doc`, `documentHandle` and
 * `dispatch` throw. Anything with its own state, reducer, capability or
 * effects throws.
 *
 * Everything here imports `@embedpdf/core` as types only, so the eval app
 * can point `@embedpdf/core` at `./redirect/core` without a cycle.
 */
import type {
  AnyPlugin,
  CapabilityToken,
  DocumentsCapability,
  Engine,
  GlobalState,
  HostClock,
  HostFetch,
  HostPlatform,
  HostPrinter,
  Kernel,
  KernelStatus,
  PluginScope,
  SettingsApi,
  SettingsChangedEvent,
  Unsubscribe,
} from '@embedpdf/core';
import { PluginError, toPluginError } from '@embedpdf/core';
import { AppFunctionPins } from './app-functions';
import { createEngineBridge, type EngineBridge } from './engine-bridge';
import { plainChangedKeys } from './literal-keys';
import { hostsNextFrame, isRustPlugin, type RustPluginDef } from './plugins';
import { rusty, toError, Wire, type RustKernelClass } from './proxy';
import { carriedSettings } from './rehydrate';
import { withStampFonts } from './stamp-fonts';
import { appSync } from './sync';

/** One frame at 60 Hz: the most often store listeners hear of changes. */
const FRAME_MS = 16;

let RustKernel: RustKernelClass | undefined;

/** The `WasmKernel` class to build kernels with: `wasm/` (after its
 *  `init()`) in a browser, `wasm-node/` under Node. */
export function setWasmKernel(kernel: RustKernelClass): void {
  RustKernel = kernel;
}

let wasmMemoryBytes: (() => number) | undefined;

/** The wasm module's `wasm_memory_bytes` export (`crates/epdf-web/src/exports
 *  .rs`), the whole module's linear memory in bytes. Set alongside
 *  [`setWasmKernel`]: `wasm/` in a browser, `wasm-node/` under Node. */
export function setWasmMemoryBytes(fn: () => number): void {
  wasmMemoryBytes = fn;
}

/** Each kernel this module built, by the object `createKernel` returned, so
 *  `kernelCounts` can reach its bridge and wire (and through the wire its
 *  Rust handle) without widening the public `Kernel` type. Dev-only, for the
 *  eval build's memory soak test. */
const tables = new WeakMap<Kernel, { bridge: EngineBridge; wire: Wire }>();

/** The wire of a kernel `createKernel` built: what `documentSync` calls
 *  the Rust kernel through. Throws for any other kernel. */
export function kernelWire(kernel: Kernel): Wire {
  const table = tables.get(kernel);
  if (!table) throw new Error('[core-wasm] not a kernel createKernel built');
  return table.wire;
}

/** Every kernel `createKernel` built and has not yet destroyed, so a debug
 *  hook that has no reference of its own (`examples/rust-kernel-eval`'s
 *  `window.__epdfCounts`, called from a document the framework wrappers
 *  built) can still read counts, and so a destroyed or ambiguous default
 *  fails loudly instead of silently reporting the wrong (or a dead)
 *  kernel's counts. */
const liveKernels = new Set<Kernel>();

/** Live entries in every table this session's memory tasks are chasing, for
 *  `kernel` (built by [`createKernel`]; defaults to the sole live kernel,
 *  throwing if there is none or more than one): the harness's
 *  `appFunctions` (the app's functions the settings hold),
 *  `refs`/`promises`/`heldFns` (the `$fn` ids some Rust callback still
 *  holds), `described` capabilities, `aborts`, `tokens` (the token names
 *  the harness knows), the engine bridge's
 *  `hosts` (its own entries), `allHosts` (every bridge's: the one table
 *  they share) and `documents`, the wire's `fns`/`wireRefs`/`proxies`, and
 *  `wasmBytes`, the wasm module's own linear memory.
 *
 *  `refs` is the harness's table, not the wire's: the two are not the same
 *  count. The wire holds an unpinned ref's function weakly and drops its
 *  entry when a `FinalizationRegistry` callback releases it in the kernel,
 *  so the two only agree once the engine has run those callbacks; an answer
 *  the wire reuses releases its undecoded fresh refs at once (`proxy.ts`).
 *  Both are reported, under different keys, so a merge can never hide a
 *  gap between them. `aborts` is `WasmKernel`'s table of taken promises
 *  still abortable. */
export function kernelCounts(kernel?: Kernel): Record<string, number> {
  if (kernel === undefined) {
    if (liveKernels.size === 0) throw new Error('[core-wasm] kernelCounts: no live kernel');
    if (liveKernels.size > 1) {
      throw new Error(
        `[core-wasm] kernelCounts: ${liveKernels.size} live kernels; pass one explicitly`,
      );
    }
    [kernel] = liveKernels;
  }
  const entry = tables.get(kernel);
  if (!entry) throw new Error('[core-wasm] kernelCounts: not a kernel createKernel built');
  const harness = JSON.parse(rusty(() => entry.wire.rust.debug_counts())) as Record<string, number>;
  const { refs: wireRefs, ...wireRest } = entry.wire.counts();
  const wasmBytes = wasmMemoryBytes ? wasmMemoryBytes() : NaN;
  return { ...harness, ...entry.bridge.counts(), ...wireRest, wireRefs, wasmBytes };
}

/** A TypeScript plugin the shim runs: an `id`, a `scope`, and an `init`
 *  that runs once its owner exists. A `PluginDefinition`'s `create` (an API
 *  the Rust kernel would have to serve) and its `state`, `settings` and
 *  `inScope` are refused by [`checkJsPlugin`]. */
type JsPlugin = Pick<AnyPlugin, 'id' | 'scope'> & {
  init?: (ctx: never) => void | Promise<void>;
};

const UNSUPPORTED = ['state', 'settings', 'create', 'inScope'] as const;

function checkJsPlugin(plugin: JsPlugin): void {
  for (const member of UNSUPPORTED) {
    if ((plugin as Record<string, unknown>)[member] !== undefined) {
      throw new Error(
        `[core-wasm] JS plugin "${plugin.id}" has ${member}; only init-only JS plugins run in the eval build`,
      );
    }
  }
}

type Cleanup = () => void | Promise<void>;

/** Render's live `host.releaseImage`: the render plugin's raster store
 *  reports the `$host` id of each image its last Rust handle let go of, and
 *  this kernel's bridge releases it. Added here, not in `renderPlugin`
 *  (`./plugins`): the factory runs before there is a bridge. */
function withReleaseImage(config: unknown, bridge: EngineBridge): unknown {
  const base = (config ?? {}) as { host?: Record<string, unknown> };
  return { ...base, host: { ...base.host, releaseImage: (n: number) => bridge.release(n) } };
}

/** What the Rust kernel calls to download a URL source
 *  (`crates/epdf-web/src/fetch.rs`): one `fetch(url, { signal })` with the
 *  app's `fetch` when the kernel names its pin (`appFetch`), else the host's, else the global one read at the call, as the TypeScript
 *  kernel's `fetchUrlSource` does. It answers the response's `ok` and
 *  `status`, the file on demand, and an `abort` the kernel calls when the
 *  tab closes. The file stays here: the kernel gets it as the bridge's
 *  `$host` (which `engine.open` decodes and the kernel releases), plus its
 *  first bytes for the PDF header check. */
export function urlFetch(
  bridge: EngineBridge,
  hostFetch: HostFetch | undefined,
  appFetch?: (pin: string) => HostFetch | undefined,
) {
  return (url: string, pin?: string) => {
    const controller = new AbortController();
    const given = pin === undefined ? undefined : appFetch?.(pin);
    const fetchFile = given ?? hostFetch ?? (globalThis as { fetch?: HostFetch }).fetch;
    const answer = Promise.resolve().then(() => {
      if (!fetchFile) return undefined;
      // Called as a plain function: the browser's own `fetch` refuses any other `this`.
      return fetchFile(url, { signal: controller.signal });
    });
    // A rejection the kernel never reads (it read `response` first) is not unhandled.
    answer.catch(() => {});
    return {
      response: answer.then((response) =>
        response ? { ok: response.ok, status: response.status } : { noFetch: true },
      ),
      body: async () => {
        const response = await answer;
        const bytes = new Uint8Array(await response!.arrayBuffer());
        return { bytes: { $host: bridge.hold(bytes) }, head: Array.from(bytes.subarray(0, 1028)) };
      },
      abort: (reason?: unknown) => controller.abort(reason),
    };
  };
}

export function createKernel(opts: {
  engine: Engine;
  plugins: AnyPlugin[];
  /** Kept for the signature; the Rust kernel reports to `console.error`. */
  report?: (error: unknown) => void;
  /** The viewer settings the app registered (`kernel.getSettings()`). */
  settings?: unknown;
  /** The host's time. Only its `nextFrame` crosses, as the frames plugins
   *  animate on (else the hosts' `scheduler`, `setHosts`): the Rust kernel
   *  keeps its own timers. */
  clock?: HostClock;
  /** The page's way out of the viewer, such as `browserPlatform()` of `@embedpdf/web`: which
   *  addresses open, and how one opens, a file is saved, one is picked and a message shows. */
  platform?: HostPlatform;
  /** Where prints go, such as `browserPrinter()` of `@embedpdf/web`. Without one, and without a
   *  `printer` among the settings, nothing prints. */
  printer?: HostPrinter;
  /** How a `{ kind: 'url' }` source downloads: `fetch`'s own shape, called
   *  with the URL and the document's cancel `signal`. Default: the global
   *  `fetch`. The Rust kernel downloads under the loading tab through it
   *  (`urlFetch`). */
  fetch?: HostFetch;
}): Kernel {
  const { engine } = opts;
  const report = opts.report ?? ((error: unknown) => console.error('[kernel]', error));
  const rustPlugins: RustPluginDef[] = [];
  const jsPlugins: JsPlugin[] = [];
  for (const plugin of opts.plugins as (JsPlugin | RustPluginDef)[]) {
    if (isRustPlugin(plugin)) {
      rustPlugins.push(plugin);
    } else {
      checkJsPlugin(plugin);
      jsPlugins.push(plugin);
    }
  }
  if (!RustKernel) throw new Error('[core-wasm] setWasmKernel(WasmKernel) before createKernel');

  const bridge = createEngineBridge(engine as never);
  const wire = new Wire(bridge);
  const pins = new AppFunctionPins(bridge, wire);
  const stampFonts = rustPlugins.find((p) => p.stampFonts)?.stampFonts;
  if (stampFonts) wire.stampFonts = withStampFonts(engine, stampFonts);
  const configOf = (p: RustPluginDef): unknown => {
    if (p.$rust === 'render') return withReleaseImage(p.config, bridge);
    return p.$rust === 'i18n' ? wire.i18nSettings(p.config) : p.config;
  };
  const specs = rustPlugins.map((p) => ({ factory: p.$rust, config: wire.encode(configOf(p)) }));
  const Rust = RustKernel;
  const rust = (() => {
    try {
      // Read once: a getter may answer only once, and the rights are in it.
      const given = carriedSettings(opts.settings);
      const settings =
        given === undefined ? undefined : JSON.stringify(wire.encode(pins.crossing(given)));
      const clock = opts.clock;
      const nextFrame = clock?.nextFrame
        ? (run: (timeMs: number) => void) => clock.nextFrame!(run)
        : hostsNextFrame();
      return new Rust(
        JSON.stringify(specs),
        bridge,
        wire.callJs,
        wire.releaseJs,
        settings,
        nextFrame,
        urlFetch(bridge, opts.fetch, (pin) => pins.fetchOf(pin)),
        pins.host(opts.platform, opts.printer),
      );
    } catch (error) {
      throw toError(error);
    }
  })();
  wire.attach(rust);

  const listeners = new Set<() => void>();
  // One notification per burst of store changes, after the Rust call that
  // made them returns. The Rust store notifies synchronously on every
  // reducer change, and each notification ran every subscribed hook from
  // inside that call: a camera move made several passes over hundreds of
  // hooks. The caches still invalidate at once, so a read in between sees
  // the new state.
  //
  // At most one notification a frame, too: a change after a quiet frame
  // flushes at once, and the rest of that frame's changes wait for its end.
  // Each engine answer is a task of its own, and opening a document answers
  // one measurement read per page, so per-task flushing ran every hook once
  // per page and queued every later engine answer behind those passes.
  let flushing = false;
  let flushedAt = -Infinity;
  const flush = () => {
    flushing = false;
    flushedAt = performance.now();
    for (const listener of [...listeners]) listener();
  };
  /** The open checks of the document JS plugins' contexts (`makeContext`). */
  const openChecks = new Set<() => void>();
  let checking = false;
  const subscription = rust.subscribe(() => {
    wire.changes++;
    wire.bump();
    // Once the Rust call that changed the store returns, not from inside it:
    // a check reads the state, and an aborted task may call back into Rust.
    if (openChecks.size > 0 && !checking) {
      checking = true;
      queueMicrotask(() => {
        checking = false;
        for (const check of [...openChecks]) check();
      });
    }
    if (flushing) return;
    flushing = true;
    const wait = flushedAt + FRAME_MS - performance.now();
    if (wait > 0) setTimeout(flush, wait);
    else queueMicrotask(flush);
  });

  /** The settings calls over the Rust store for `token` (the kernel's own
   *  with none). `getSettings()` keeps its object until a setting changes,
   *  as the TS store does, so a selector over it can compare by identity.
   *  It reads the settings' text only when their revision moved. */
  const settingsApi = (token?: string): SettingsApi<unknown> => {
    let revision: number | undefined;
    let text: string | undefined;
    let value: unknown;
    const decodeSettings = (settings: unknown): unknown =>
      token === 'i18n'
        ? wire.decodeI18nSettings(settings)
        : token === undefined
          ? pins.own(appSync(wire.decode(settings)))
          : wire.decode(settings);
    return {
      getSettings: () => {
        const now = rusty(() => wire.rust.settings_revision(token));
        if (now === revision) return value;
        const next = rusty(() => wire.rust.get_settings(token));
        revision = now;
        if (next !== text) {
          text = next;
          value = decodeSettings(JSON.parse(next));
        }
        return value;
      },
      updateSettings: (changes) => {
        const encoded = wire.encode(
          token === 'i18n'
            ? wire.i18nSettings(changes)
            : token === undefined
              ? pins.crossing(carriedSettings(changes))
              : changes,
        );
        rusty(() => wire.rust.update_settings(token, JSON.stringify(encoded ?? {})));
      },
      resetSettings: () => rusty(() => wire.rust.reset_settings(token)),
      onSettingsChanged: (listener, options) =>
        wire.subscribeSettings(options?.signal, () => {
          const id = rusty(() =>
            wire.rust.on_settings_changed(token, (json) => {
              const event = plainChangedKeys(JSON.parse(json)) as SettingsChangedEvent<unknown>;
              return listener({ ...event, settings: decodeSettings(event.settings) });
            }),
          );
          return () => wire.rust.unsubscribe(id);
        }),
    };
  };
  const viewerSettings = settingsApi();
  const pluginSettings = new Map<string, SettingsApi<unknown>>();

  const documents = wire.documents() as DocumentsCapability;
  // After the kernel's own listener, which evicted the closed document's
  // capabilities from its memo.
  documents.onClosed(() => wire.evict());
  const name = (token: CapabilityToken<unknown>) => token.name;

  // ── init-only JS plugins ──
  /** Teardowns by owner (`null` for the workspace), until the owner goes:
   *  a document's entry leaves with it. */
  const cleanups = new Map<string | null, Cleanup[]>();
  /** Each init-only JS plugin instance's lifetime, by owner (a document id, or null). */
  const lifetimes = new Map<string | null, AbortController[]>();
  /** Every teardown `fn` returned a promise from, as `destroy` awaits. */
  const teardowns: Promise<void>[] = [];
  const runCleanup = (fn: Cleanup) => {
    try {
      const done = fn();
      if (done && typeof (done as Promise<void>).then === 'function') {
        teardowns.push(Promise.resolve(done).then(undefined, report));
      }
    } catch (error) {
      report(error);
    }
  };
  const unsupported = (plugin: JsPlugin, member: string) => () => {
    throw new Error(
      `[core-wasm] JS plugin "${plugin.id}": ctx.${member} is not supported; only init-only JS plugins run in the eval build`,
    );
  };
  const makeContext = (plugin: JsPlugin, doc: string | null) => {
    const list: Cleanup[] = cleanups.get(doc) ?? [];
    cleanups.set(doc, list);
    const core = () => (kernel.getState() as GlobalState).core;
    // The instance's lifetime (#1211). Aborted when its owner's teardown
    // runs (`runCleanups`), and for a document plugin once the Rust call
    // that took the document out of the Rust kernel's state returns: that
    // is the close's first step (`close_session`, `unpublish_slot`), from
    // which the Rust kernel's own `is_open()` answers false for the
    // document's plugins. `isOpen()` reads that state, so it is false from
    // the same step.
    const lifetime = new AbortController();
    const ended = lifetimes.get(doc) ?? [];
    lifetimes.set(doc, ended);
    ended.push(lifetime);
    const present = () =>
      doc === null
        ? wire.lifecycle !== 'ending' && !finalState
        : !finalState && core().documents[doc] !== undefined;
    const isOpen = () => !lifetime.signal.aborted && present();
    if (doc !== null) {
      const check = () => {
        if (!present()) lifetime.abort();
      };
      openChecks.add(check);
      lifetime.signal.addEventListener('abort', () => openChecks.delete(check), { once: true });
    }
    /**
     * `cancellable(capability, undefined, task, lifetime)` of `@embedpdf/core`
     * (`packages/core/main/src/cancellable.ts`): the close rejects it
     * `instance-closed` and aborts the task, and its promise carries `abort()`,
     * which rejects `operation-cancelled` and aborts the task the same way.
     */
    const whileOpen = <T>(task: Promise<T>): Promise<T> & { abort(reason?: unknown): void } => {
      if (!isOpen()) lifetime.abort();
      const { signal } = lifetime;
      const abortable = task as Promise<T> & { abort?: (reason?: unknown) => void };
      let abort!: (reason?: unknown) => void;
      const raced = new Promise<T>((resolve, reject) => {
        // Once it stopped or its task settled, the race is over: a second stop
        // would abort the task twice.
        let over = false;
        const detach = () => {
          over = true;
          signal.removeEventListener('abort', onClose);
        };
        const stop = (reason: unknown, error: PluginError) => {
          if (over) return;
          detach();
          abortable.abort?.(reason);
          reject(error);
        };
        const onClose = () =>
          stop(
            signal.reason,
            new PluginError('instance-closed', plugin.id, 'the instance closed during the call', {
              cause: signal.reason,
            }),
          );
        abort = (reason) =>
          stop(
            reason,
            new PluginError('operation-cancelled', plugin.id, 'operation cancelled', {
              cause: reason,
            }),
          );
        // Listened to even after a stop: a late rejection is never left unhandled.
        task.then(
          (value) => {
            detach();
            resolve(value);
          },
          (error) => {
            detach();
            reject(toPluginError(plugin.id, error));
          },
        );
        if (signal.aborted) onClose();
        else signal.addEventListener('abort', onClose, { once: true });
      });
      return Object.assign(raced, { abort });
    };
    const ctx = {
      id: plugin.id,
      engine,
      documentId: doc ?? undefined,
      // The engine's handles live behind the Rust kernel's sessions.
      documentHandle: unsupported(plugin, 'documentHandle'),
      // An init-only plugin has no slice: the TS kernel's lease for it
      // reads `undefined`. Its actions could reach no reducer here.
      getState: () => undefined,
      dispatch: unsupported(plugin, 'dispatch'),
      subscribe: (listener: () => void) => kernel.subscribe(listener),
      core,
      document: () => {
        const { documents: metas, activeId } = core() as {
          documents: Record<string, unknown>;
          activeId: string | null;
        };
        const id = doc ?? activeId;
        return id ? (metas[id] ?? null) : null;
      },
      get: (token: CapabilityToken<unknown>) => kernel.capability(token, doc ?? undefined),
      tryGet: (token: CapabilityToken<unknown>) => kernel.tryCapability(token, doc ?? undefined),
      forDocument: (token: CapabilityToken<unknown>, id: string) => kernel.capability(token, id),
      tryForDocument: (token: CapabilityToken<unknown>, id: string) =>
        kernel.tryCapability(token, id),
      // Once its owner is gone, at once, as the TS kernel does: a late
      // registration cannot leak.
      cleanup: (fn: Cleanup) => (cleanups.get(doc) === list ? list.push(fn) : runCleanup(fn)),
      isOpen,
      whileOpen,
    };
    Object.defineProperty(ctx, 'doc', { enumerable: true, get: unsupported(plugin, 'doc') });
    return ctx;
  };
  const runCleanups = (doc: string | null) => {
    for (const lifetime of lifetimes.get(doc) ?? []) lifetime.abort();
    lifetimes.delete(doc);
    const list = cleanups.get(doc);
    cleanups.delete(doc);
    for (const fn of list ?? []) runCleanup(fn);
  };
  /** Set while the workspace plugins' inits run inside `start()`, and for
   *  good if one fails. */
  let jsPhase: 'idle' | 'starting' | 'failed' = 'idle';
  /** The workspace plugins' inits, one at a time and awaited, as the TS
   *  kernel runs them inside `start()`; then the hooks that run each
   *  document plugin's init per opened document. A failed init fails
   *  `start()` and the kernel. */
  const startJsPlugins = async () => {
    jsPhase = 'starting';
    try {
      for (const plugin of jsPlugins) {
        if (plugin.scope === 'document') continue;
        if (wire.lifecycle === 'ending') return; // destroy() raced us
        await plugin.init?.(makeContext(plugin, null) as never);
      }
    } catch (error) {
      jsPhase = 'failed';
      wire.lifecycle = 'ending';
      runCleanups(null);
      throw error;
    }
    jsPhase = 'idle';
    if (wire.lifecycle === 'ending') return;
    wire.lifecycle = 'started';
    const perDocument = jsPlugins.filter((p) => p.scope === 'document');
    if (perDocument.length === 0) return;
    const opened = (doc: string) => {
      for (const plugin of perDocument) {
        try {
          Promise.resolve(plugin.init?.(makeContext(plugin, doc) as never)).catch(report);
        } catch (error) {
          report(error);
        }
      }
    };
    // Deferred, so an init's calls do not re-enter the kernel mid-event.
    documents.onOpened((event) => queueMicrotask(() => opened(event.documentId)));
    documents.onClosed((event) => runCleanups(event.documentId));
    for (const doc of documents.list()) if (doc.status === 'ready') opened(doc.id);
  };

  let started: Promise<void> | undefined;
  let destroyed: Promise<void> | undefined;
  /** The state once the Rust side is freed: what its destroyed store
   *  answered last, as the TS kernel's `getState()` keeps answering. */
  let finalState: GlobalState | undefined;

  const kernel: Kernel = {
    engine,
    documents,
    capability: <T>(token: CapabilityToken<T>, documentId?: string) => {
      if (finalState || jsPhase === 'failed') {
        throw new Error(`[kernel] capability("${name(token)}") on a ${kernel.getStatus()} kernel`);
      }
      return wire.capability(name(token), documentId) as T;
    },
    // A kernel failed by a JS plugin's init: the TS kernel has cleared its
    // workspace capabilities and opens no document, so nothing resolves.
    tryCapability: <T>(token: CapabilityToken<T>, documentId?: string) =>
      finalState || jsPhase === 'failed'
        ? null
        : (wire.tryCapability(name(token), documentId) as T | null),
    scopeOf: (token) => rusty(() => wire.rust.scope_of(name(token))) as PluginScope,
    ...(viewerSettings as SettingsApi<ReturnType<Kernel['getSettings']>>),
    settingsOf: ((token: CapabilityToken<unknown>) => {
      let api = pluginSettings.get(name(token));
      if (!api) {
        api = settingsApi(name(token));
        // Throws here, as the TS kernel's does, for a plugin with no settings.
        api.getSettings();
        pluginSettings.set(name(token), api);
      }
      return api;
    }) as Kernel['settingsOf'],
    subscribe: (listener): Unsubscribe => {
      listeners.add(listener);
      return () => void listeners.delete(listener);
    },
    getState: () => finalState ?? (wire.getState() as GlobalState),
    getStatus: () => {
      if (finalState) return 'destroyed';
      const now = rusty(() => wire.rust.status()) as KernelStatus;
      if (now === 'destroying' || now === 'destroyed') return now;
      if (jsPhase === 'failed') return 'failed';
      // Rust is through its own plugins; the JS ones still init.
      if (jsPhase === 'starting' && now === 'started') return 'starting';
      return now;
    },
    start: () => {
      // Before the memo, as the TS kernel checks: a failed kernel's second
      // `start()` rejects with this, not with the first one's error.
      const now = kernel.getStatus();
      if (now === 'destroying' || now === 'destroyed' || now === 'failed') {
        return Promise.reject(new Error(`[kernel] start() on a ${now} kernel`));
      }
      return (started ??= wire.rust.start().then(startJsPlugins, (error) => {
        throw toError(error, (v) => wire.decode(v));
      }));
    },
    // Frees the Rust side once its destroy settles. After that, as on the
    // TS kernel, `getStatus()` answers 'destroyed', `tryCapability` null,
    // `getState()` the destroyed store's state, and `start()` rejects;
    // `capability` throws, and the rest throws `[core-wasm] kernel
    // destroyed` (`Wire.rust`).
    destroy: () =>
      (destroyed ??= (async () => {
        liveKernels.delete(kernel);
        wire.lifecycle = 'ending';
        for (const doc of [...cleanups.keys()]) runCleanups(doc);
        try {
          await rust.destroy();
        } catch (error) {
          report(toError(error));
        }
        // Asynchronous teardowns are awaited, as the TS kernel's scopes
        // await them; after `rust.destroy()` starts, so it still starts at
        // once.
        await Promise.all(teardowns.splice(0));
        // After destroy settles, not before: `rust.destroy()` closes every
        // session, and closing dispatches document-removed actions the
        // shim's subscription (`wire.bump()`) still needs to see, matching
        // the TS kernel's own order (`packages/core/main/src/kernel.ts`,
        // closing sessions before it clears its own listeners).
        rust.unsubscribe(subscription);
        // `wire.dispose()` stays after `free()`, not before: `free()`'s own
        // Drop cascade is what calls back into JS through `wire.callJs` to
        // release the raster store's still-cached images (`withReleaseImage`
        // in this file), through the same `fns` table `dispose()` clears and
        // the same `dead` flag that makes `callJs` refuse to run at all. See
        // the "Review fixes" deviation in `.superpowers/sdd/task-7-report.md`
        // for why moving `wire.dispose()` earlier, as first proposed, is not
        // safe here: it silently drops that release instead of throwing.
        const last = wire.getState() as GlobalState;
        const kept = { core: last.core, plugins: { ...last.plugins } };
        rust.free();
        wire.dispose();
        bridge.dispose();
        finalState = kept;
      })()),
  };
  tables.set(kernel, { bridge, wire });
  liveKernels.add(kernel);
  return kernel;
}
