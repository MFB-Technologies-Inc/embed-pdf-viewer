/**
 * What an app gives the viewer in place of the viewer's own way (`openUri`, `saveFile`,
 * `pickFile`, `alert`, `printer`, `fetch`), and what the page gives every viewer in it (the
 * `platform` and the `printer` of `createKernel`), as the Rust kernel holds them
 * (`crates/epdf-web/src/platform.rs`).
 *
 * Each crosses as its pin: one function per value, so the same value given again (a framework's
 * follower, at every render) is the same setting and no change, and reads back from the settings
 * as itself. The kernel lets go of a pin as of any function it was handed. An object, a platform
 * or a printer, has one pin, called with a member's name first, so its members are read at each
 * call and keep their `this`. The app's own functions are called without one, as upstream does.
 *
 * What an app's function returns stays here (`openUri: (uri) => window.open(uri)` answers a
 * window, which could not cross): the kernel only learns when it ended, and how.
 */
import type { HostFetch, HostPlatform, HostPrinter, StagedPrint } from '@embedpdf/core';
import { Canonical, type EngineBridge } from './engine-bridge';
import type { Wire } from './proxy';

type Fn = (...args: unknown[]) => unknown;

/** The viewer's settings that hold one of these. */
const SETTINGS = ['openUri', 'saveFile', 'pickFile', 'alert', 'printer', 'fetch'] as const;
type Setting = (typeof SETTINGS)[number];

/** A sheet and the options of a `stage()`, as `JsPrinter` sends them. */
interface RefSheet {
  image: { blob(): Promise<Blob> };
  widthPt: number;
  heightPt: number;
}
interface RefStage {
  name: string;
  aborted?: boolean;
  onAbort?(listener: () => void): void;
}

/** The printer each printer that follows a prop hands its prints to now (`printerNow` of
 *  `@embedpdf/core`, which keeps its own table to itself). */
const followed = new WeakMap<HostPrinter, HostPrinter>();

/** Note that `printer` prints with `latest` from now on. */
export function followPrinter(printer: HostPrinter, latest: HostPrinter): void {
  followed.set(printer, latest);
}

const isThenable = (value: unknown): value is PromiseLike<unknown> =>
  typeof (value as PromiseLike<unknown> | null | undefined)?.then === 'function';

/** When `out` ends, without what it answers. */
export const ended = (out: unknown): unknown =>
  isThenable(out) ? Promise.resolve(out).then(() => undefined) : undefined;

/** `stage()`'s options, with the kernel's signal as an `AbortSignal`. */
function stageOptions({ name, aborted, onAbort }: RefStage): {
  name: string;
  signal?: AbortSignal;
} {
  if (!onAbort) return { name };
  const controller = new AbortController();
  if (aborted) controller.abort();
  else onAbort(() => controller.abort());
  return { name, signal: controller.signal };
}

const stagedPrint = (staged: StagedPrint) => ({
  print: () => ended(staged.print()),
  destroy: () => void staged.destroy(),
});

export class AppFunctionPins {
  private readonly pins = new Map<Setting | 'platform', WeakMap<object, Fn>>();
  private readonly owners = new WeakMap<Fn, object>();

  constructor(
    private readonly bridge: EngineBridge,
    private readonly wire: Wire,
  ) {}

  /** `settings`, a copy the caller made, with each of the app's functions as its pin. */
  crossing(settings: unknown): unknown {
    if (settings === null || typeof settings !== 'object') return settings;
    const own = settings as Record<string, unknown>;
    for (const name of SETTINGS) {
      const value = own[name];
      const given = name === 'printer' ? value !== null && typeof value === 'object' : false;
      if (typeof value === 'function' || given) own[name] = this.pin(name, value as object);
    }
    return own;
  }

  /** The settings the kernel answers, with the app's own values in their places: `settings` is a
   *  decoded copy, changed in place. */
  own<T>(settings: T): T {
    if (settings === null || typeof settings !== 'object') return settings;
    const members = settings as Record<string, unknown>;
    for (const name of SETTINGS) {
      const owner = this.owners.get(members[name] as Fn);
      if (owner) members[name] = owner;
    }
    return settings;
  }

  /** What the page gives the kernel, as `WasmKernel` takes it. */
  host(platform: HostPlatform | undefined, printer: HostPrinter | undefined): string {
    return JSON.stringify(
      this.wire.encode({
        ...(platform ? { platform: this.pin('platform', platform) } : {}),
        ...(printer ? { printer: this.pin('printer', printer) } : {}),
      }),
    );
  }

  /** The app's `fetch` whose pin crossed as `name` (`js:<id>`). */
  fetchOf(name: string): HostFetch | undefined {
    const pin = this.wire.functionOf(name);
    return pin && (this.owners.get(pin) as HostFetch | undefined);
  }

  private pin(name: Setting | 'platform', value: object): Fn {
    let pins = this.pins.get(name);
    if (!pins) this.pins.set(name, (pins = new WeakMap()));
    let pin = pins.get(value);
    if (!pin) {
      pin = this.make(name, value);
      pins.set(value, pin);
      this.owners.set(pin, value);
    }
    return pin;
  }

  private make(name: Setting | 'platform', value: object): Fn {
    if (name === 'platform') return this.platformPin(value as HostPlatform);
    if (name === 'printer') return this.printerPin(value as HostPrinter);
    const app = value as Fn;
    if (name === 'pickFile') return (request) => this.picked(() => app(request));
    return (...args) => ended(app(...args));
  }

  private platformPin(platform: HostPlatform): Fn {
    return (member, value) => {
      switch (member) {
        case 'has':
          return typeof platform[value as keyof HostPlatform] === 'function';
        case 'addressOf':
          return platform.addressOf(value as string) ?? null;
        case 'openUri':
          return ended(platform.openUri(value as string));
        case 'saveFile':
          return ended(platform.saveFile(value as File));
        case 'pickFile':
          return this.picked(() => platform.pickFile!(value as never));
        case 'alert':
          return ended(platform.alert!(value as string));
        default:
          throw new Error(`[core-wasm] the platform has no ${String(member)}`);
      }
    };
  }

  private printerPin(printer: HostPrinter): Fn {
    return (member, what, options) => {
      switch (member) {
        case 'needsTap':
          return printer.needsTap === true;
        case 'printsPdf':
          return typeof printer.stagePdf === 'function';
        case 'followed': {
          const now = followed.get(printer);
          return now ? this.pin('printer', now) : null;
        }
        case 'stage':
          return this.stage(printer, what as RefSheet[], options as RefStage);
        case 'stagePdf':
          return Promise.resolve(
            printer.stagePdf!(what as Uint8Array, stageOptions(options as RefStage)),
          ).then(stagedPrint);
        default:
          throw new Error(`[core-wasm] the printer has no ${String(member)}`);
      }
    };
  }

  private async stage(printer: HostPrinter, sheets: RefSheet[], options: RefStage) {
    const { name, signal } = stageOptions(options);
    const pages = await Promise.all(
      sheets.map(async ({ image, widthPt, heightPt }) => ({
        image: await image.blob(),
        widthPt,
        heightPt,
      })),
    );
    signal?.throwIfAborted();
    return stagedPrint(await printer.stage(pages, { name, ...(signal ? { signal } : {}) }));
  }

  /**
   * The file `pick` answers, as the kernel takes it. Held here as itself, so JavaScript that asked
   * for it gets the very `File`, unread. A Rust plugin reads bytes at once, which a `File` can't
   * give: for one the file is read first, and its bytes go with it (`$hostBytes`). Whoever asked
   * lets go of both.
   */
  private picked(pick: () => unknown): unknown {
    const unread = this.wire.takePicking();
    const cross = async (file: unknown) => {
      if (file === null || typeof file !== 'object') return null;
      const { name = '', type = '' } = file as Partial<File>;
      let held: Record<string, number>;
      if (unread) held = { $host: this.wire.holdPick(file) };
      else {
        const bytes = new Uint8Array(await (file as Blob).arrayBuffer());
        const id = this.bridge.hold(bytes);
        const host = this.bridge.hold(file, [id]);
        held = { $host: host, $hostBytes: id, $byteLength: bytes.byteLength };
      }
      return new Canonical({ $file: { name, type, bytes: held } });
    };
    // Called before anything is awaited: a browser opens its dialog only in the user's click.
    return Promise.resolve(pick()).then(cross);
  }
}
