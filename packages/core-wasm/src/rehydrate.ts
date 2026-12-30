/**
 * Where a capability's JSON is not what the UI expects, by member name.
 *
 * `REHYDRATE` fixes a decoded result. A `{"$host": n}` needs no entry: the
 * decoder swaps every one for the engine bridge's live value, which is what
 * render's `getPlan` handles need. `PREPARE` fixes arguments before they are
 * encoded. Task 9 adds entries as the UI reaches more members. Arguments
 * that still hold a `Blob` after `PREPARE` are read by `readBinarySources`
 * (`Wire.call` in `proxy.ts`).
 */
import { PluginError } from '@embedpdf/core';
import { pageTransform, type PageTransform, type Rotation } from '@embedpdf/core-geometry';
import { Held, isAbortSignal, isPlain, readBlobs } from './engine-bridge';
import { ended } from './app-functions';
import { syncSetting } from './sync';

type Obj = Record<string, unknown>;

/** The transform members `pageTransform` computes, compared before swapping. */
const TRANSFORM_DATA = [
  'rotation',
  'viewWidth',
  'viewHeight',
  'contentWidth',
  'contentHeight',
  'deviceWidth',
  'deviceHeight',
  'renderScale',
  'viewScale',
  'baseScale',
  'zoom',
  'cssMatrix',
] as const;

/**
 * A laid-out page's transform, rebuilt with `pageTransform` so its six
 * methods run in JavaScript: a live kernel prints the transform's data
 * without them (`visible_page_json` in `crates/plugins/stage/src/harness.rs`).
 * The inputs come back out of the page: its display box over
 * `contentScale` is the page size in points (rounded to a millionth, which
 * undoes the division's last-bit error for any size a PDF writes), and
 * `deviceWidth / contentWidth` is the device pixel ratio. A rebuilt
 * transform that differs from the kernel's in any member is a real drift
 * between this rebuild and the kernel's own math, with no ref-backed
 * transform to fall back on, so it throws.
 */
const points = (n: number) => Math.round(n * 1e6) / 1e6;

function withPageTransform(page: Obj): Obj {
  const t = page.transform as Obj & PageTransform;
  const rotation = t.rotation as Rotation;
  const quarter = rotation === 90 || rotation === 270;
  const scale = page.contentScale as number;
  const width = (quarter ? page.height : page.width) as number;
  const height = (quarter ? page.width : page.height) as number;
  const rebuilt = pageTransform({
    pageSize: { width: points(width / scale), height: points(height / scale) },
    rotation,
    scale: t.viewScale,
    baseScale: t.baseScale,
    dpr: t.deviceWidth / t.contentWidth,
  });
  const differs = TRANSFORM_DATA.filter((key) => rebuilt[key] !== t[key]);
  if (differs.length > 0) {
    const error = new Error(
      `[core-wasm] a rebuilt pageTransform differs from the kernel's in ${differs.join(', ')}`,
    );
    console.error(error, { kernel: t, rebuilt });
    throw error;
  }
  return { ...page, transform: rebuilt };
}

/** The render plugin's snapshot, its picture made a promise once (`live_snapshot_json` in
 *  `crates/plugins/render/src/harness.rs`). The signature plugin's `getSnapshot` has no picture. */
function withPicture(snapshot: Obj): Obj {
  const { image, number: _number, ...held } = snapshot;
  if (typeof image !== 'function') return snapshot;
  const picture = (image as () => Promise<unknown>)();
  picture.catch(() => {}); // nobody may ever ask for it
  return { ...held, image: picture };
}

const REHYDRATE: Partial<Record<string, (value: unknown) => unknown>> = {
  listVisiblePages: (pages) => (pages as Obj[]).map(withPageTransform),
  getPageFrame: (page) => withPageTransform(page as Obj),
  getSnapshot: (snapshot) => withPicture(snapshot as Obj),
};

export function rehydrate(member: string, value: unknown): unknown {
  const fix = REHYDRATE[member];
  return fix && value !== undefined && value !== null ? fix(value) : value;
}

/** `preparePrint()`'s answer (`live_print` in `crates/plugin-conformance/src/scenario.rs`) as
 *  upstream's `PreparedPrint`: its `quality` is read each time, as printing can change it. Once
 *  the kernel is `gone`, the print is over as one that was destroyed, and keeps what it last was. */
export function preparedPrint(value: unknown, gone: () => boolean): unknown {
  const { qualityNow, ...live } = value as Obj & {
    quality: unknown;
    qualityNow(): unknown;
    print(options?: unknown): Promise<void>;
    destroy(): void;
  };
  let { quality } = live;
  const read = () => {
    if (!gone()) quality = qualityNow();
    return quality;
  };
  return {
    ...live,
    get quality() {
      return read();
    },
    print: (options?: unknown) => {
      if (gone()) {
        const error = new PluginError('invalid-input', 'documents', 'this print was disposed');
        return Promise.reject(error);
      }
      // A promise of its own, so one that fails with nobody waiting is reported.
      return live.print(options).finally(read);
    },
    destroy: () => {
      if (!gone()) live.destroy();
    },
  };
}

const isBlob = (value: unknown): value is Blob =>
  typeof Blob !== 'undefined' && value instanceof Blob;

const isPlainObject = (value: unknown): value is Obj =>
  value !== null && typeof value === 'object' && Object.getPrototypeOf(value) === Object.prototype;

/** Whether a `Blob` sits anywhere in `value`'s arrays and plain objects. */
export const hasBlob = (value: unknown): boolean => {
  if (isBlob(value)) return true;
  if (Array.isArray(value)) return value.some(hasBlob);
  if (isPlainObject(value)) return Object.values(value).some(hasBlob);
  return false;
};

/** A `Blob`'s `type` as `mimeType` and a `File`'s `name`, where they are set. */
const blobFacts = (blob: Blob): Obj => {
  const name = (blob as File).name;
  return {
    ...(blob.type ? { mimeType: blob.type } : {}),
    ...(typeof name === 'string' && name.length > 0 ? { name } : {}),
  };
};

/** `value` with `of(blob)` for every `Blob` in its arrays and plain objects. */
export function mapBlobs(value: unknown, of: (blob: Blob) => unknown): unknown {
  if (isBlob(value)) return of(value);
  if (Array.isArray(value)) return value.map((item) => mapBlobs(item, of));
  if (!isPlainObject(value)) return value;
  return Object.fromEntries(
    Object.entries(value).map(([key, member]) => [key, mapBlobs(member, of)]),
  );
}

const bytesOf = async (blob: Blob) => new Uint8Array(await blob.arrayBuffer());

/**
 * `value` with every `Blob` in its arrays and plain objects read to bytes,
 * keeping what `resolveBinarySource` (`@embedpdf/engine-core`,
 * `resource/BinarySource.ts`) would take from it. A `Blob` in a member
 * named `data` (a `BinaryPayload`'s, or an `AttachmentFileSource`'s) becomes
 * its bytes, and its type and file name fill the object's `mimeType` and
 * `name` where those are absent. Any other `Blob` is a whole `BinarySource`
 * and becomes the payload `{data, mimeType?, name?}`. Every capability
 * member that takes a `Blob` takes it in one of those two places.
 */
export async function readBinarySources(value: unknown): Promise<unknown> {
  if (isBlob(value)) return { data: await bytesOf(value), ...blobFacts(value) };
  if (Array.isArray(value)) return Promise.all(value.map(readBinarySources));
  if (!isPlainObject(value)) return value;
  const out: Obj = {};
  for (const [key, member] of Object.entries(value)) {
    out[key] =
      key === 'data' && isBlob(member) ? await bytesOf(member) : await readBinarySources(member);
  }
  if (isBlob(value.data)) {
    for (const [key, fact] of Object.entries(blobFacts(value.data))) {
      if (out[key] === undefined) out[key] = fact;
    }
  }
  return out;
}

/** An open source holding a `Blob` (a picked `File`) as a thunk that reads
 *  it: the kernel takes a source thunk's promise, and a `Blob` cannot cross
 *  synchronously. */
const readable = (source: unknown): unknown => (hasBlob(source) ? () => readBlobs(source) : source);

/** A `KeyStroke`'s members, read off whatever carries them: the chrome's
 *  `useCommandShortcuts` passes the `KeyboardEvent` itself, whose members
 *  are prototype getters the encoder's own-property walk never sees. */
const keyStroke = (event: unknown): unknown => {
  if (event === null || typeof event !== 'object') return event;
  const e = event as Obj;
  return {
    key: e.key,
    ...(typeof e.code === 'string' ? { code: e.code } : {}),
    ctrlKey: e.ctrlKey,
    metaKey: e.metaKey,
    altKey: e.altKey,
    shiftKey: e.shiftKey,
  };
};

/** Anything with members: a function too, which would cross as a reference alone. */
const isObject = (value: unknown): value is Obj =>
  (typeof value === 'object' && value !== null) || typeof value === 'function';

/** An `Identity`'s members. */
export const IDENTITY = [
  'userId',
  'displayName',
  'email',
  'title',
  'organization',
  'organizationalUnit',
  'groupId',
];

/** The members of `object` named in `names`, each read once by name, so one
 *  that is inherited or not enumerable is there too. An `undefined` one is
 *  left out. */
export function pick(object: object, names: readonly string[]): Record<string, unknown> {
  const out: Record<string, unknown> = {};
  for (const name of names) {
    const value = (object as Record<string, unknown>)[name];
    if (value !== undefined) out[name] = value;
  }
  return out;
}

/**
 * `identity` as the wire can carry it. A plain object crosses as a copy of
 * its enumerable members, so one that is not enumerable (a `userId` a `:self`
 * permission needs) is read here by name, as are an array's and a function's.
 * Any other object crosses as itself.
 */
function carriedIdentity(identity: unknown): unknown {
  if (!isObject(identity)) return identity;
  if (Array.isArray(identity) || typeof identity === 'function') return pick(identity, IDENTITY);
  if (!isPlain(identity)) return identity;
  const rest = Object.keys(identity).filter((name) => !IDENTITY.includes(name));
  return { ...pick(identity, rest), ...pick(identity, IDENTITY) };
}

/** An array as its items by index, as the engine reads it: an array's own
 *  iterator may say more. Anything else as it is. */
const itemsOf = (value: unknown): unknown =>
  Array.isArray(value)
    ? Array.from({ length: value.length }, (_, index) => value[index] as unknown)
    : value;

/**
 * `own`, a plain copy of what an app gave, with the rights in it as the wire
 * can carry them. The copy is what keeps the viewer's own rights: an object
 * that isn't plain crosses beside a `$host` mark, the kernel adds the viewer's
 * `scope` and `identity` to it, and the engine is then handed the caller's
 * object, without them. It also reads each member once: `hasBlob` reads every
 * member before the encoder does, and would use up a getter that answers once.
 */
function carriedRights(own: Obj): Obj {
  if (own.identity) own.identity = carriedIdentity(own.identity);
  if (own.scope) own.scope = itemsOf(own.scope);
  // A connection crosses by identity (`syncSetting`), not as a copy.
  if (own.sync !== undefined) own.sync = syncSetting(own.sync);
  return own;
}

/** An open's own engine options: `carriedRights`, and its `syncStorage`
 *  whole, as the engine reads it (`Held`). */
function carriedOpen(own: Obj): Obj {
  if (isObject(own.syncStorage)) own.syncStorage = new Held(own.syncStorage);
  return carriedRights(own);
}

/** `open()`'s options as upstream's kernel reads them (`engineOptionsOf` in
 *  `packages/core/main/src/kernel.ts`): its own three by name, the engine's
 *  as a copy of the own enumerable ones. An engine option that is inherited
 *  or not enumerable is left out there too, a `scope` included. */
function openOptions(options: unknown): unknown {
  if (!isObject(options)) return options;
  const { activate, name, signal, ...own } = options;
  return {
    ...carriedOpen(own),
    ...(activate !== undefined ? { activate } : {}),
    ...(name !== undefined ? { name } : {}),
    ...(signal !== undefined ? { signal } : {}),
  };
}

/** One of `openAll()`'s documents, read as upstream reads it: `source` and
 *  `active` by name, the rest copied. */
function initialDocument(doc: unknown): unknown {
  if (!isObject(doc)) return doc;
  const { source, active, ...own } = doc;
  return {
    ...carriedOpen(own),
    source: readable(source),
    ...(active !== undefined ? { active } : {}),
  };
}

const hiddenIdentity = (settings: Obj): boolean =>
  Object.hasOwn(settings, 'identity') &&
  !Object.prototype.propertyIsEnumerable.call(settings, 'identity');

/**
 * The viewer's settings, or a change to them, as the wire can carry them.
 * Upstream's merge reads a plain object's own enumerable members, and its
 * `identity` by name where it is its own. It keeps any other object, an array
 * or a function too, as the settings, to be read by name at every open: its
 * `scope` counts where it is inherited (a class's getter) or not enumerable
 * too, so those two are read by name here.
 */
export function carriedSettings(settings: unknown): unknown {
  if (!isObject(settings)) return settings;
  return carriedRights(
    typeof settings !== 'function' && isPlain(settings) && !Array.isArray(settings)
      ? {
          ...settings,
          ...(hiddenIdentity(settings) ? pick(settings, ['identity']) : {}),
        }
      : {
          ...pick(
            settings,
            Object.keys(settings).filter((name) => name !== 'scope' && name !== 'identity'),
          ),
          ...pick(settings, ['scope', 'identity']),
        },
  );
}

const SIGNER = ['name', 'reason', 'location', 'contactInfo', 'signedAt'];

/** What `sign()` and `prepareSignature()` read off their input, by name. */
const SIGNING = [
  'field',
  'signingKey',
  'timestampAuthority',
  'signer',
  'certify',
  'lock',
  'subFilter',
  'digest',
  'contentsSizeBytes',
  'appearance',
];

/** `signing` with what limits the signature and who it names as plain data:
 *  the engine reads these by name too. A `Date` crosses as the string the
 *  engine would make of it. */
function carriedLimits(signing: Obj): Obj {
  const { certify, lock, signer } = signing;
  if (isObject(certify)) signing.certify = pick(certify, ['permission']);
  if (isObject(lock)) {
    const plain = pick(lock, ['action', 'fields', 'permission']);
    signing.lock = { ...plain, fields: itemsOf(plain.fields) };
  }
  if (isObject(signer) && signer.signedAt instanceof Date) {
    signing.signer = { ...signer, signedAt: signer.signedAt.toISOString() };
  }
  return signing;
}

/**
 * The input of a signing as upstream's plugin reads it: each member by name,
 * whatever carries it. The wire copies own enumerable members only, and a
 * `certify` or `lock` it lost would leave a signature without its limits,
 * which can't be made again. Each is read once, so a `certify` that was
 * checked is the one the engine gets.
 */
function signingInput(input: unknown, signerOf: (signer: Obj) => Obj): unknown {
  if (!isObject(input)) return input;
  const signing = pick(input, SIGNING);
  if (isObject(signing.signer)) signing.signer = signerOf(signing.signer);
  // An explicit appearance takes precedence over the mark in the signature plugin.
  if (!signing.appearance) Object.assign(signing, pick(input, ['mark']));
  return carriedLimits(signing);
}

/**
 * Refuse a `certify` or a `lock` that a copy of the own enumerable options
 * leaves out. Upstream signs without it; a signature can't be made again with
 * the limit it lost. One that the copy has is not read here, so each is read
 * once.
 */
function refuseDroppedLimits(options: Obj): void {
  for (const name of ['certify', 'lock']) {
    if (Object.prototype.propertyIsEnumerable.call(options, name)) continue;
    if (options[name] === undefined) continue;
    throw new PluginError(
      'invalid-input',
      'signature',
      `finish() can't read \`${name}\`: pass it as an own enumerable member`,
    );
  }
}

/**
 * `finish()`'s options, as upstream's plugin reads them: the field and the
 * key by name, the rest as a copy of the own enumerable ones. With `signing`
 * they are the signature plugin's, which refuses a limit the copy would drop,
 * unless the call is already cancelled: nothing is signed then. The annotation
 * plugin's `finish()` takes a `signal` alone.
 */
function finishOptions(options: unknown, signing = false): unknown {
  if (!isObject(options)) return options;
  const { field, signingKey, signal, ...own } = options;
  if (signing) {
    if (isAbortSignal(signal) && signal.aborted) return { signal };
    refuseDroppedLimits(options);
  }
  if (isObject(own.signer)) own.signer = { ...own.signer };
  return {
    ...carriedLimits(own),
    ...(field !== undefined ? { field } : {}),
    ...(signingKey !== undefined ? { signingKey } : {}),
    ...(signal !== undefined ? { signal } : {}),
  };
}

/**
 * An import's options, as upstream's annotation and form plugins read them:
 * `signal` and `history` by name, the rest as a copy of the own enumerable
 * ones. The copy is plain, so the engine is given what the plugin makes of
 * it, its `opId` included, and not the caller's object.
 */
function importOptions(options: unknown): unknown {
  if (!isObject(options)) return options;
  const { signal, history, ...own } = options;
  return {
    ...own,
    ...(history !== undefined ? { history } : {}),
    ...(signal !== undefined ? { signal } : {}),
  };
}

/** `save()`'s options, read by name. Its own `saveFile` is called without a `this`, and what it
 *  answers stays here. */
function saveOptions(options: unknown): unknown {
  if (!isObject(options)) return options;
  const own = pick(options, ['mode', 'saveFile', 'signal']);
  const saveFile = own.saveFile as ((...args: unknown[]) => unknown) | null | undefined;
  if (typeof saveFile === 'function')
    own.saveFile = (...args: unknown[]) => ended(saveFile(...args));
  else delete own.saveFile;
  return own;
}

const UI_HANDLERS = ['openUri', 'print', 'alert', 'goToPage'];

/** An app's action handlers as the kernel reads them at each call: one function that answers the
 *  ones `adapter` has now, as its members may be getters (`latestActionsUiHandlers` of
 *  `@embedpdf/web`). `null` turns the viewer's own way off. */
function uiAdapter(adapter: unknown): unknown {
  if (!isObject(adapter)) return adapter;
  return () => {
    const handlers: Obj = {};
    for (const name of UI_HANDLERS) {
      const handler = adapter[name];
      if (typeof handler !== 'function') continue;
      handlers[name] = (...args: unknown[]) => void handler.apply(adapter, args);
    }
    return handlers;
  };
}

const PREPARE: Partial<Record<string, (args: unknown[]) => unknown[]>> = {
  matchStroke: ([stroke, ...rest]) => [keyStroke(stroke), ...rest],
  // `sign()` copies the signer's own members; `prepareSignature()` hands the
  // signer to the engine, which reads it by name.
  sign: ([input, ...rest]) => [signingInput(input, (signer) => ({ ...signer })), ...rest],
  prepareSignature: ([input, ...rest]) => [
    signingInput(input, (signer) => pick(signer, SIGNER)),
    ...rest,
  ],
  finish: ([options, ...rest]) => [finishOptions(options), ...rest],
  // The signature plugin's `finish()`, under the name `Wire.proxy` gives it.
  finishSigning: ([options, ...rest]) => [finishOptions(options, true), ...rest],
  // The annotation and the form plugin's, the only two with the name.
  import: ([bundle, options, ...rest]) => [bundle, importOptions(options), ...rest],
  // The shell's `open(id, options)` has the same name.
  open: (args) =>
    typeof args[0] === 'string'
      ? args
      : args.map((arg, index) =>
          index === 0 ? readable(arg) : index === 1 ? openOptions(arg) : arg,
        ),
  save: ([id, options, ...rest]) => [id, saveOptions(options), ...rest],
  setUiAdapter: ([adapter, ...rest]) => [uiAdapter(adapter), ...rest],
  openAll: ([docs, ...rest]) => [Array.isArray(docs) ? docs.map(initialDocument) : docs, ...rest],
};

export function prepareArgs(member: string, args: unknown[]): unknown[] {
  const fix = PREPARE[member];
  return fix ? fix(args) : args;
}
