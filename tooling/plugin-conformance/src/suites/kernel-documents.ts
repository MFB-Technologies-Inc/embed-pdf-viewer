/**
 * The kernel's documents as upstream b220b1d59a has them: an id that is still
 * closing opens again, a tab says the id it gets, what the viewer does outside
 * itself goes through the platform, and the kernel saves the document itself.
 * Replayed by `crates/plugin-conformance/tests/kernel.rs`.
 *
 * A case names the upstream test it stands for in `covers`.
 */
import type { FakeDocumentSpec } from '../fake-engine';
import type { CallSpec, FnSpec, ScenarioCase, Step } from '../scenario';
import type { Suite } from '../vectors';
import {
  bytes,
  cap,
  destroy,
  doc,
  docs,
  fail,
  kernel,
  metadata,
  open,
  origin,
  probe,
  settle,
  start,
} from './kernel';

const call = (method: string, ...args: unknown[]): CallSpec => ({
  target: 'documents',
  method,
  args,
});
/** How the tabs look. */
const tabs = docs('list');
/** A source that names no id: the engine's handle gives it. */
const noId = { kind: 'bytes', bytes: { $bytes: '' } };
const down = { name: 'Error', message: 'network down' };

// ── an id that is still closing (reopen-closing-id.test.ts) ─────────────────────

const slowClose = { path: 'close', defer: 'closed-a', times: 1 };
/** A document whose first close waits for a `settle('closed-a')`. */
const closing = (over: Partial<FakeDocumentSpec> = {}): FakeDocumentSpec =>
  doc({ responses: [slowClose], ...over });

const reopenCases: ScenarioCase[] = [
  {
    name: 'reopen-after-a-ready-document',
    covers: 'opens it after a ready document, without waiting for its close',
    engine: { documents: { a: doc() } },
    steps: [
      start,
      open(bytes('a')),
      docs('onOpened', {
        $fn: 'opened',
        seq: [{ calls: [call('close', 'a'), call('open', bytes('a')), call('list')] }, {}],
      }),
      docs('close', 'a'),
      open(bytes('a')),
      tabs,
      docs('close', 'a'),
      open(bytes('a')),
      tabs,
    ],
  },
  {
    name: 'reopen-after-a-loading-document',
    covers: 'opens it after a loading document, without waiting for its close',
    engine: {
      documents: { a: doc(), b: doc() },
      // The engine has the first open and never answers it; the reopen asks again.
      responses: [{ path: 'open', defer: 'never', times: 1 }],
    },
    steps: [
      start,
      open(bytes('a')),
      tabs,
      docs('onOpened', {
        $fn: 'opened',
        seq: [{ calls: [call('close', 'a'), call('open', bytes('a')), call('list')] }, {}],
      }),
      open(bytes('b')),
      tabs,
    ],
  },
  {
    name: 'reopen-after-a-failed-document',
    covers: 'opens it after a failed document, without waiting for its close',
    engine: { documents: { a: doc() }, responses: [{ path: 'open', error: down, times: 1 }] },
    steps: [
      start,
      docs('onOpenFailed', {
        $fn: 'failed',
        calls: [call('close', 'a'), call('open', bytes('a')), call('list')],
      }),
      open(bytes('a')),
      tabs,
    ],
  },
  {
    name: 'reopen-after-an-awaited-close',
    covers: 'opens it after a ready or failed document whose close was awaited',
    engine: { documents: { a: doc() }, responses: [{ path: 'open', error: down, times: 1 }] },
    steps: [
      start,
      open(bytes('a')),
      docs('close', 'a'),
      open(bytes('a')),
      docs('close', 'a'),
      open(bytes('a')),
      tabs,
    ],
  },
  {
    name: 'reopen-after-an-awaited-close-of-a-loading-document',
    covers: 'opens it after a loading document whose close was awaited',
    engine: {
      documents: { a: doc() },
      responses: [{ path: 'open', defer: 'never', times: 1 }],
    },
    steps: [start, open(bytes('a')), tabs, docs('close', 'a'), open(bytes('a')), tabs],
  },
  {
    name: 'reopen-gets-its-tab-at-once',
    covers: 'gives it its tab at once, and asks the engine when the close has finished',
    engine: { documents: { a: closing(), b: doc() } },
    steps: [
      start,
      open(bytes('a')),
      open(bytes('b')),
      docs('close', 'a'),
      open(bytes('a')),
      tabs,
      docs('getActiveId'),
      settle('closed-a'),
      tabs,
    ],
  },
  {
    name: 'reopen-with-an-id-its-source-gives',
    covers: 'opens one whose id its source gives',
    engine: { documents: { a: closing() } },
    steps: [
      start,
      open(bytes('a')),
      docs('close', 'a'),
      open({ $fn: 'source', resolves: bytes('a') }),
      tabs,
      settle('closed-a'),
      tabs,
    ],
  },
  {
    name: 'reopen-with-an-id-only-the-engine-knows',
    covers: 'opens one whose id only the engine knows',
    engine: { documents: { a: closing() }, defaultDocument: 'a' },
    steps: [start, open(noId), docs('close', 'a'), open(noId), tabs, settle('closed-a'), tabs],
  },
  {
    name: 'open-all-opens-a-closing-id',
    covers: 'openAll() opens it too',
    engine: { documents: { a: closing() } },
    steps: [
      start,
      open(bytes('a')),
      docs('close', 'a'),
      docs('openAll', [{ source: bytes('a') }]),
      tabs,
      settle('closed-a'),
      tabs,
    ],
  },
  {
    name: 'a-second-reopen-is-refused',
    covers: 'refuses a second one with conflict: the first has the id',
    engine: { documents: { a: closing() } },
    steps: [
      start,
      open(bytes('a')),
      docs('close', 'a'),
      open(bytes('a')),
      open(bytes('a')),
      settle('closed-a'),
      tabs,
    ],
  },
  {
    name: 'closing-the-one-that-waits',
    covers: 'cancels it at once, and resolves when both have closed',
    engine: { documents: { a: closing() } },
    steps: [
      start,
      open(bytes('a')),
      docs('close', 'a'),
      open(bytes('a')),
      docs('close', 'a'),
      tabs,
      settle('closed-a'),
      docs('has', 'a'),
    ],
  },
  {
    name: 'the-one-that-waits-leaves-its-id-to-the-next',
    covers: 'leaves the id to the next one',
    engine: { documents: { a: closing() } },
    steps: [
      start,
      open(bytes('a')),
      docs('close', 'a'),
      open(bytes('a')),
      docs('close', 'a'),
      open(bytes('a')),
      settle('closed-a'),
      tabs,
    ],
  },
  {
    name: 'destroy-waits-for-the-close-and-never-opens-it',
    covers: 'destroy() waits for the close too, and never opens it',
    engine: { documents: { a: closing() } },
    steps: [
      start,
      open(bytes('a')),
      docs('close', 'a'),
      open(bytes('a')),
      destroy,
      kernel('getStatus'),
      settle('closed-a'),
      kernel('getStatus'),
    ],
  },
  {
    name: 'closed-just-as-the-other-close-ends',
    covers: 'never opens it, and leaves the id free',
    engine: { documents: { a: closing() } },
    steps: [
      start,
      open(bytes('a')),
      docs('close', 'a'),
      open(bytes('a')),
      docs('onClosed', { $fn: 'closed', seq: [{ calls: [call('close', 'a')] }, {}] }),
      settle('closed-a'),
      open(bytes('a')),
      tabs,
    ],
  },
  {
    name: 'no-password-prompt-once-closed',
    covers: 'shows no password prompt for one whose id only the engine knows',
    engine: {
      documents: {
        a: closing(),
        locked: doc({
          id: 'a',
          security: { passwordPrompt: { state: 'required', incorrect: false } },
        }),
      },
      responses: [
        { path: 'open', value: { $document: 'a' }, times: 1 },
        { path: 'open', value: { $document: 'locked' }, times: 1 },
      ],
    },
    steps: [
      start,
      open(bytes('a')),
      docs('close', 'a'),
      open(noId),
      tabs,
      docs('onClosed', { $fn: 'closed', seq: [{ calls: [call('close', 'a')] }, {}] }),
      settle('closed-a'),
      docs('has', 'a'),
    ],
  },
  {
    name: 'an-open-is-never-answered-with-the-next-one',
    covers: 'never answers its own open() with the new one',
    engine: { documents: { a: doc() } },
    steps: [
      start,
      docs('onOpened', {
        $fn: 'opened',
        seq: [{ calls: [call('close', 'a'), call('open', bytes('a'), { name: 'second' })] }, {}],
      }),
      open(bytes('a')),
      tabs,
    ],
  },
  {
    name: 'a-late-download-leaves-the-next-one-unsaved',
    covers: 'leaves the new one its unsaved changes when a late download ends',
    engine: {
      documents: {
        a: doc({
          local: true,
          security: { allows: '*' },
          responses: [{ path: 'download', defer: 'read' }],
        }),
      },
    },
    steps: [
      start,
      open(bytes('a')),
      docs('download', 'a'),
      docs('close', 'a'),
      open(bytes('a')),
      edit('a'),
      settle('read', { $bytes: 'JVBERi0=' }),
      docs('get', 'a'),
    ],
  },
  {
    name: 'a-failed-url-shows-once-the-old-one-has-closed',
    covers: 'shows a failed download when the old one has closed, so a retry can open',
    engine: { documents: { a: closing() } },
    fetch: fetching({ ok: false, status: 403 }, { ok: true, status: 200 }),
    steps: [
      start,
      open(bytes('a')),
      docs('close', 'a'),
      open({ kind: 'url', id: 'a', url: '/a.pdf' }),
      tabs,
      settle('closed-a'),
      tabs,
      docs('retry', 'a'),
      tabs,
    ],
  },
  {
    name: 'a-failed-url-is-cancelled-at-once',
    covers: 'cancels at once when it is closed after its download failed',
    engine: { documents: { a: closing() } },
    fetch: fetching({ ok: false, status: 403 }),
    steps: [
      start,
      open(bytes('a')),
      docs('close', 'a'),
      open({ kind: 'url', id: 'a', url: '/a.pdf' }),
      docs('close', 'a'),
      settle('closed-a'),
      tabs,
    ],
  },
  {
    name: 'a-retry-cancelled-before-it-began',
    covers: 'leaves the failed document its tab and its id',
    engine: { documents: { a: doc() }, responses: [{ path: 'open', error: down, times: 1 }] },
    steps: [
      start,
      open(bytes('a')),
      docs('onOpened', { $fn: 'opened' }),
      docs('retry', 'a', { signal: { $signal: { aborted: true } } }),
      open({ $fn: 'source', resolves: bytes('a') }),
      docs('getOrder'),
      docs('retry', 'a'),
      docs('close', 'a'),
      docs('has', 'a'),
    ],
  },
  {
    name: 'a-ticket-onto-an-open-id-fails-cleanly',
    covers: 'a ticket that reconciles onto an id that is already open fails cleanly',
    engine: { documents: { a: doc() } },
    steps: [
      start,
      open(bytes('a')),
      open({ $fn: 'source', resolves: bytes('a') }),
      tabs,
      docs('getActiveId'),
    ],
  },
  // ── onIdChanged and onActiveChanged (documents-events.test.ts) ──────────────────
  {
    name: 'id-changed-for-a-function-and-a-source-without-an-id',
    covers: 'says the id a tab gets while it opens, for a function and a source without an id',
    engine: { documents: { doc: doc(), fn: doc() }, defaultDocument: 'doc' },
    steps: [
      start,
      docs('onIdChanged', { $fn: 'idChanged' }),
      docs('openAll', [{ source: { $fn: 'source', resolves: bytes('fn') } }]),
      docs('openAll', [{ source: noId }]),
      tabs,
    ],
  },
  {
    name: 'id-changed-on-a-retry',
    covers: 'says the id a failed tab gets when a retry opens it',
    engine: {
      documents: { doc: doc() },
      defaultDocument: 'doc',
      responses: [{ path: 'open', error: down, times: 1 }],
    },
    steps: [
      start,
      docs('onIdChanged', { $fn: 'idChanged' }),
      docs('openAll', [{ source: noId }]),
      docs('retry', 'pending:1'),
      tabs,
    ],
  },
  {
    name: 'id-changed-stays-quiet-for-a-source-with-an-id',
    covers: 'stays quiet for a source with an id, a retry included',
    engine: {
      documents: { a: doc(), b: doc() },
      responses: [{ path: 'open', error: down, times: 1 }],
    },
    steps: [
      start,
      docs('onIdChanged', { $fn: 'idChanged' }),
      open(bytes('a')),
      docs('retry', 'a'),
      open(bytes('b')),
    ],
  },
  ...(['an-open', 'a-retry'] as const).map(
    (how): ScenarioCase => ({
      name: `id-changed-comes-first-on-${how}`,
      covers: `comes before the store’s subscribers and onActiveChanged, on ${how.replace('-', ' ')}`,
      engine: {
        documents: { doc: doc() },
        defaultDocument: 'doc',
        responses:
          how === 'an-open'
            ? [{ path: 'open', defer: 'open' }]
            : [
                { path: 'open', error: down, times: 1 },
                { path: 'open', defer: 'open' },
              ],
      },
      steps: [
        start,
        docs('openAll', [{ source: noId }]),
        ...(how === 'an-open' ? [] : [docs('retry', 'pending:1')]),
        docs('onIdChanged', {
          $fn: 'idChanged',
          calls: [call('list'), call('getOrder'), call('getActiveId'), call('get', 'pending:1')],
        }),
        kernel('subscribe', { $fn: 'subscriber', calls: [call('getActiveId')] }),
        docs('onActiveChanged', { $fn: 'active' }),
        settle('open', { $document: 'doc' }),
      ],
    }),
  ),
  {
    name: 'an-id-changed-listener-closes-a-locked-document',
    covers: 'lets a listener close the document, a locked one too',
    engine: {
      documents: {
        doc: doc({ security: { passwordPrompt: { state: 'required', incorrect: false } } }),
      },
      defaultDocument: 'doc',
    },
    steps: [
      start,
      docs('onIdChanged', { $fn: 'idChanged', calls: [call('close', 'doc')] }),
      open(noId),
      tabs,
    ],
  },
  {
    name: 'an-id-changed-listener-selects-the-document',
    covers: 'says once which document is active when a listener selects the document',
    engine: { documents: { other: doc(), doc: doc() }, defaultDocument: 'doc' },
    steps: [
      start,
      open(bytes('other')),
      docs('onIdChanged', { $fn: 'idChanged', calls: [call('setActive', 'doc')] }),
      docs('onActiveChanged', { $fn: 'active' }),
      kernel('subscribe', { $fn: 'subscriber', calls: [call('getActiveId')] }),
      open(noId, { activate: false }),
    ],
  },
  {
    name: 'one-active-event-when-a-subscriber-selects-another-tab',
    covers: 'fires once, after every subscriber has read, when a subscriber selects another tab',
    engine: { documents: { a: doc(), b: doc(), c: doc() } },
    steps: [
      start,
      open(bytes('a')),
      open(bytes('b')),
      open(bytes('c')),
      kernel('subscribe', { $fn: 'selects', seq: [{ calls: [call('setActive', 'b')] }, {}] }),
      kernel('subscribe', { $fn: 'reads', calls: [call('getActiveId')] }),
      docs('onActiveChanged', { $fn: 'active' }),
      docs('setActive', 'a'),
    ],
  },
  {
    name: 'no-active-event-when-a-subscriber-selects-the-same-tab',
    covers: 'stays quiet when a subscriber selects the active document again',
    engine: { documents: { a: doc(), b: doc() } },
    steps: [
      start,
      open(bytes('a')),
      open(bytes('b')),
      docs('onActiveChanged', { $fn: 'active' }),
      kernel('subscribe', { $fn: 'selects', seq: [{ calls: [call('setActive', 'b')] }, {}] }),
      docs('setActive', 'a'),
      docs('getActiveId'),
    ],
  },
];

/** The document's own change, as the engine confirms it: it has unsaved changes. */
function edit(id: string): Step {
  return {
    op: 'emit',
    doc: id,
    event: { type: 'metadata.updated', origin, metadata, cache: null },
  };
}

/** A `fetch` that answers these in turn, each with a PDF's first bytes. */
function fetching(...answers: { readonly ok: boolean; readonly status: number }[]): FnSpec {
  return {
    $fn: 'fetch',
    seq: answers.map((answer) => ({
      resolves: {
        ...answer,
        arrayBuffer: { $fn: 'arrayBuffer', resolves: { $bytes: 'JVBERi0xLjc=' } },
      },
    })),
  };
}

// ── the platform (platform.test.ts, settings.test.ts) ───────────────────────────

const addresses = {
  'www.acme.com': 'https://www.acme.com',
  'https://a.test': 'https://a.test',
  'https://b.test': 'https://b.test',
  'https://c.test': 'https://c.test',
};
const CONTRACT = {
  $file: { name: 'contract.pdf', type: 'application/pdf', bytes: { $bytes: 'JVBERg==' } },
};
const PICTURE = {
  $file: { name: 'Contract p1.png', type: 'image/png', bytes: { $bytes: 'cG5n' } },
};
/** A host that does everything; the user picks `CONTRACT` in its dialog. */
const host = {
  addresses,
  pickFile: { $fn: 'platform.pickFile', resolves: CONTRACT },
  alert: { $fn: 'platform.alert' },
};
const app = (name: string, answer: Omit<FnSpec, '$fn'> = {}): FnSpec => ({
  $fn: `app.${name}`,
  ...answer,
});
const closedByUser = { name: 'AbortError', message: 'Closed.' };
const inViewer = (method: string, ...args: unknown[]): Step => cap('platform', method, args);
const inA = (method: string, ...args: unknown[]): Step => cap('platform', method, args, 'a');
const change = (settings: Record<string, unknown>): Step => kernel('updateSettings', settings);
const twoDocuments = { documents: { a: doc(), b: doc() } };
const untitled = { title: null };
const stampTool = {
  id: 'stamp',
  page: { kind: 'objectNumber', objectNumber: 3 },
  point: { x: 10, y: 20 },
};

const platformCases: ScenarioCase[] = [
  {
    name: 'open-uri-is-the-hosts',
    covers: 'opening an address is the host’s when the app gives no function of its own',
    platform: host,
    steps: [
      kernel('getSettings'),
      inViewer('isReplaced', 'openUri'),
      inViewer('openUri', 'www.acme.com'),
    ],
  },
  {
    name: 'open-uri-is-the-apps',
    covers: 'is the app’s function when it gives one, with the address checked and the document',
    platform: host,
    settings: { openUri: app('openUri') },
    engine: twoDocuments,
    steps: [
      start,
      open(bytes('a')),
      open(bytes('b')),
      inA('openUri', 'www.acme.com'),
      inViewer('openUri', 'https://b.test'),
      inA('isReplaced', 'openUri'),
    ],
  },
  {
    name: 'an-address-that-must-not-open',
    covers: 'opens an address that isn’t allowed nowhere: not the app’s function, not the host',
    platform: host,
    settings: { openUri: app('openUri') },
    steps: [
      inViewer('openUri', 'javascript:alert(1)'),
      inViewer('addressOf', 'javascript:alert(1)'),
      inViewer('addressOf', 'www.acme.com'),
      change({ openUri: null }),
      inViewer('openUri', 'javascript:alert(1)'),
    ],
  },
  {
    name: 'open-uri-follows-the-setting',
    covers: 'follows the setting while the viewer runs, and goes back to the host’s',
    platform: host,
    settings: { openUri: app('first') },
    steps: [
      inViewer('openUri', 'https://a.test'),
      change({ openUri: app('second') }),
      inViewer('openUri', 'https://b.test'),
      change({ openUri: null }),
      inViewer('openUri', 'https://c.test'),
    ],
  },
  {
    name: 'open-uri-failures-are-reported',
    covers:
      'reports what the app’s function throws or rejects with, and answers that it was handled',
    platform: host,
    settings: { openUri: app('openUri', { throws: { name: 'Error', message: 'no dialog' } }) },
    steps: [
      inViewer('openUri', 'https://a.test'),
      change({
        openUri: app('openUri', { rejects: { name: 'Error', message: 'the dialog failed' } }),
      }),
      inViewer('openUri', 'https://a.test'),
    ],
  },
  {
    name: 'no-platform-opens-nothing',
    covers: 'opens nothing in a kernel whose host gave no platform',
    settings: { openUri: app('openUri') },
    steps: [inViewer('openUri', 'https://a.test'), inViewer('addressOf', 'https://a.test')],
  },
  {
    name: 'an-alert-is-the-hosts',
    covers: 'a message is the host’s to show when the app gives no function of its own',
    platform: host,
    steps: [
      inViewer('isReplaced', 'alert'),
      inViewer('alert', 'Fill in your name.', { title: 'Form' }),
    ],
  },
  {
    name: 'an-alert-is-the-apps',
    covers: 'is the app’s when it gives one, with its title and its document',
    platform: host,
    settings: { alert: app('alert') },
    engine: twoDocuments,
    steps: [
      start,
      open(bytes('a')),
      open(bytes('b')),
      inA('alert', 'One', { title: 'Form' }),
      inViewer('alert', 'Two', untitled),
      inA('isReplaced', 'alert'),
    ],
  },
  {
    name: 'alerts-never-wait',
    covers: 'goes to the app one after another, and never waits for the one before',
    platform: host,
    settings: { alert: app('alert', { defer: 'dialog' }) },
    steps: [
      inViewer('alert', 'one', untitled),
      inViewer('alert', 'two', untitled),
      inViewer('alert', 'three', untitled),
    ],
  },
  {
    name: 'an-alert-follows-the-setting',
    covers: 'a message follows the setting while the viewer runs, and goes back to the host’s',
    platform: host,
    settings: { alert: app('alert') },
    steps: [
      inViewer('alert', 'to the app', untitled),
      change({ alert: null }),
      inViewer('alert', 'to the host', untitled),
    ],
  },
  {
    name: 'alert-failures-are-reported',
    covers: 'reports what the app’s function throws or rejects with',
    platform: host,
    settings: { alert: app('alert', { throws: { name: 'Error', message: 'no dialog' } }) },
    steps: [
      inViewer('alert', 'Hello', untitled),
      change({ alert: app('alert', { rejects: { name: 'Error', message: 'the dialog failed' } }) }),
      inViewer('alert', 'Hello', untitled),
    ],
  },
  {
    name: 'a-host-without-an-alert',
    covers: 'is shown nowhere by a host without an alert',
    platform: { addresses },
    steps: [inViewer('alert', 'Hello', untitled)],
  },
  {
    name: 'no-platform-shows-nothing',
    covers:
      'is shown nowhere without a platform, and still reaches the app’s function in a kernel whose host gave no platform',
    steps: [
      inViewer('alert', 'Hello', untitled),
      change({ alert: app('alert') }),
      inViewer('alert', 'Hello', untitled),
    ],
  },
  {
    name: 'save-file-is-the-hosts',
    covers: 'saving a file is the host’s when the app gives no function of its own',
    platform: host,
    steps: [
      inViewer('isReplaced', 'saveFile'),
      inViewer('saveFile', PICTURE, { kind: 'snapshot' }),
    ],
  },
  {
    name: 'save-file-is-the-apps',
    covers:
      'is the app’s function when it gives one, with the kind and the document; names no document for a stamp library or a signature; calls the app’s function at once',
    platform: host,
    settings: { saveFile: app('saveFile') },
    engine: twoDocuments,
    steps: [
      start,
      open(bytes('a')),
      open(bytes('b')),
      inA('saveFile', PICTURE, { kind: 'snapshot' }),
      inViewer('saveFile', PICTURE, { kind: 'stamp-library' }),
      inA('saveFile', PICTURE, { kind: 'stamp-library' }),
      inA('saveFile', PICTURE, { kind: 'signature' }),
      inA('saveFile', PICTURE, { kind: 'of-my-own' }),
      inA('isReplaced', 'saveFile'),
    ],
  },
  {
    name: 'save-file-cancelled-or-failed',
    covers: 'says when the user cancelled, and rejects with what else went wrong',
    platform: host,
    settings: { saveFile: app('saveFile', { rejects: closedByUser }) },
    steps: [
      inViewer('saveFile', PICTURE, { kind: 'snapshot' }),
      change({
        saveFile: app('saveFile', { throws: { name: 'Error', message: 'the disk is full' } }),
      }),
      inViewer('saveFile', PICTURE, { kind: 'snapshot' }),
    ],
  },
  {
    name: 'nobody-saves-files',
    covers: 'is refused when neither the app nor the host saves files',
    steps: [inViewer('saveFile', PICTURE, { kind: 'snapshot' })],
  },
  {
    name: 'pick-file-is-the-hosts',
    covers: 'asking for a file is the host’s when the app gives no function of its own',
    platform: host,
    steps: [
      inViewer('isReplaced', 'pickFile'),
      inViewer('pickFile', { kind: 'document', accept: '.pdf' }),
    ],
  },
  {
    name: 'pick-file-is-the-apps',
    covers:
      'is the app’s when it gives one, with the document it goes into and the tool; names no document for a document, a stamp library or a signature; calls the app’s function at once',
    platform: host,
    settings: { pickFile: app('pickFile', { returns: null }) },
    engine: twoDocuments,
    steps: [
      start,
      open(bytes('a')),
      open(bytes('b')),
      inA('pickFile', { kind: 'stamp', accept: 'image/png', tool: stampTool }),
      inA('pickFile', { kind: 'attachment' }),
      inViewer('pickFile', { kind: 'stamp-library' }),
      inA('pickFile', { kind: 'document' }),
      inA('pickFile', { kind: 'stamp-library' }),
      inA('pickFile', { kind: 'signature' }),
      inA('isReplaced', 'pickFile'),
    ],
  },
  {
    name: 'pick-file-answers',
    covers: 'takes a file, a promise of one, null, and nothing at all',
    platform: host,
    settings: {
      pickFile: app('pickFile', {
        seq: [{ returns: CONTRACT }, { resolves: CONTRACT }, { returns: null }, {}],
      }),
    },
    steps: [1, 2, 3, 4].map(() => inViewer('pickFile', { kind: 'stamp' })),
  },
  {
    name: 'pick-file-cancelled-or-failed',
    covers: 'is no file when the user cancelled, and rejects with what else went wrong',
    platform: host,
    settings: { pickFile: app('pickFile', { rejects: closedByUser }) },
    steps: [
      inViewer('pickFile', { kind: 'attachment' }),
      change({
        pickFile: app('pickFile', { throws: { name: 'Error', message: 'the drive is offline' } }),
      }),
      inViewer('pickFile', { kind: 'attachment' }),
    ],
  },
  {
    name: 'pick-file-follows-the-setting',
    covers: 'follows the setting while the viewer runs, and goes back to the host’s',
    platform: host,
    settings: { pickFile: app('pickFile', { returns: null }) },
    steps: [
      inViewer('pickFile', { kind: 'pages' }),
      change({ pickFile: null }),
      inViewer('pickFile', { kind: 'pages' }),
    ],
  },
  ...[
    { name: 'a-host-without-a-file-dialog', platform: { addresses } },
    { name: 'no-platform-picks-nothing' },
  ].map(
    (over): ScenarioCase => ({
      covers: 'is refused by a host without a dialog, or without a platform; the app’s still works',
      steps: [
        inViewer('pickFile', { kind: 'stamp' }),
        change({ pickFile: app('pickFile', { returns: CONTRACT }) }),
        inViewer('pickFile', { kind: 'stamp' }),
      ],
      ...over,
    }),
  ),
  {
    name: 'a-url-downloads-with-the-apps-fetch',
    covers: 'is the app’s fetch before the host’s, the latest one, and the host’s once it goes',
    engine: { documents: { a: doc(), b: doc(), c: doc() } },
    fetch: { ...fetching({ ok: true, status: 200 }), $fn: 'host.fetch' },
    settings: { fetch: { ...fetching({ ok: true, status: 200 }), $fn: 'app.fetch' } },
    steps: [
      start,
      open({ kind: 'url', id: 'a', url: '/a.pdf' }),
      change({ fetch: { ...fetching({ ok: true, status: 200 }), $fn: 'later.fetch' } }),
      open({ kind: 'url', id: 'b', url: '/b.pdf' }),
      change({ fetch: null }),
      open({ kind: 'url', id: 'c', url: '/c.pdf' }),
    ],
  },
  ...(
    [
      ['without-declaring-it', {}],
      ['that-requires-it', { requires: ['platform'] }],
      ['that-names-it-optional', { optional: ['platform'] }],
    ] as const
  ).map(
    ([how, declared]): ScenarioCase => ({
      name: `a-plugin-${how}-has-the-platform`,
      covers: 'resolves the platform for its own document',
      plugins: [
        probe({
          id: 'website',
          scope: 'document',
          connect: { openUri: 'https://a.test' },
          ...declared,
        }),
      ],
      platform: host,
      settings: { openUri: app('openUri') },
      engine: { documents: { a: doc() } },
      steps: [start, open(bytes('a'))],
    }),
  ),
  {
    name: 'the-platform-of-a-document-outlives-it',
    covers:
      'the documents and the platform keep to their document before it opens, once it closes and when it opens again (in-scope.test.ts)',
    platform: host,
    settings: { openUri: app('openUri') },
    engine: { documents: { a: doc(), b: doc() } },
    steps: [
      start,
      open(bytes('b')),
      inA('openUri', 'https://a.test'),
      open(bytes('a')),
      inA('openUri', 'https://a.test'),
      docs('close', 'a'),
      inA('openUri', 'https://a.test'),
      cap('platform', 'openUri', ['https://a.test'], ''),
    ],
  },
];

/** The documents capability from inside a document's scope (in-scope.test.ts). */
const scopeCases: ScenarioCase[] = [
  {
    name: 'documents-in-scope-keep-to-their-document',
    covers: 'keeps to its document before it opens, once it closes and when it opens again',
    engine: { documents: { a: doc({ security: { allows: '*' } }), b: doc() } },
    steps: [
      start,
      open(bytes('b')),
      cap('documents', 'get', [], 'a'),
      cap('documents', 'canDownload', [], 'a'),
      open(bytes('a')),
      cap('documents', 'get', [], 'a'),
      cap('documents', 'canDownload', [], 'a'),
      docs('close', 'a'),
      cap('documents', 'get', [], 'a'),
      cap('documents', 'canDownload', [], 'a'),
      cap('documents', 'listPages', [], 'a'),
      open(bytes('a')),
      cap('documents', 'get', [], 'a'),
    ],
  },
  {
    name: 'documents-in-scope-never-use-the-active-one',
    covers: 'is empty and refuses once the document in scope closes, and never uses the active one',
    engine: {
      documents: {
        a: doc({ security: { allows: '*' } }),
        b: doc({
          security: { allows: '*' },
          responses: [{ path: 'download', value: { $bytes: 'JVBERi0=' } }],
        }),
      },
    },
    steps: [
      start,
      open(bytes('a')),
      open(bytes('b')),
      docs('close', 'a'),
      cap('documents', 'get', [], 'a'),
      cap('documents', 'getRevision', [], 'a'),
      cap('documents', 'canPrint', [], 'a'),
      cap('documents', 'download', [], 'a'),
    ],
  },
  {
    name: 'an-empty-id-is-an-id',
    covers: 'an empty string is an id, and not the active document',
    engine: { documents: { b: doc({ security: { allows: '*' } }) } },
    steps: [
      start,
      open(bytes('b')),
      cap('documents', 'get', [], ''),
      cap('documents', 'canDownload', [], ''),
      docs('get', ''),
      docs('canDownload', ''),
      docs('download', ''),
    ],
  },
];

// ── saving the document (save.test.ts) ──────────────────────────────────────────

const PDF = { $bytes: 'JVBERi0=' };
/** What the document's file is at its nth read: byte n. */
const nth = (n: number) => ({ $bytes: Buffer.from([n]).toString('base64') });
const local = (
  responses: FakeDocumentSpec['responses'] = [{ path: 'download', value: PDF }],
  over: Partial<FakeDocumentSpec> = {},
): FakeDocumentSpec => doc({ local: true, security: { allows: '*' }, responses, ...over });
const reads = (count: number) =>
  Array.from({ length: count }, (_, n) => ({ path: 'download', value: nth(n + 1), times: 1 }));
/** A plugin that logs what the kernel runs around a read, and after a save. */
const logging = (
  id: string,
  afterSave: true | { rejects: { name: string; message: string } } | { defer: string } = true,
) => probe({ id, scope: 'document', aroundDownload: true, afterSave });
const contract = open(bytes('a'), { name: 'Contract' });
const unsaved = docs('get', 'a');
const uploading = app('saveFile', { defer: 'upload' });

const saveCases: ScenarioCase[] = [
  {
    name: 'the-host-saves-the-document',
    covers: 'is the host without a saveFile, with the file named after the document',
    platform: host,
    engine: { documents: { a: local(), 'b.PDF': local(), c: local() } },
    steps: [
      start,
      contract,
      edit('a'),
      docs('save'),
      unsaved,
      open(bytes('b.PDF'), { name: 'b.PDF' }),
      docs('save'),
      open(bytes('c')),
      docs('save'),
    ],
  },
  {
    name: 'the-app-saves-the-document',
    covers: 'is the app’s saveFile when it gave one, told what the file is and whose',
    platform: host,
    settings: { saveFile: app('saveFile') },
    engine: { documents: { a: local(), b: local() } },
    steps: [
      start,
      contract,
      open(bytes('b')),
      docs('save', 'a'),
      change({ saveFile: null }),
      docs('save', 'a'),
    ],
  },
  {
    name: 'one-saves-own-save-file',
    covers: 'is one save’s own saveFile before the app’s',
    platform: host,
    settings: { saveFile: app('saveFile') },
    engine: { documents: { a: local() } },
    steps: [start, contract, docs('save', undefined, { saveFile: { $fn: 'once' } })],
  },
  {
    name: 'nobody-saves-the-document',
    covers: 'is nobody in a kernel without either: refused before anything runs',
    plugins: [logging('p')],
    engine: { documents: { a: local() } },
    steps: [start, contract, docs('save')],
  },
  {
    name: 'a-save-that-may-not-run',
    covers: 'refuses without doc.download, and with no document open',
    platform: host,
    settings: { saveFile: app('saveFile') },
    engine: { documents: { a: local(undefined, { security: { allows: ['doc.print'] } }) } },
    steps: [start, contract, docs('save'), docs('close', 'a'), docs('save')],
  },
  {
    name: 'a-save-passes-the-mode-on',
    covers: 'passes the mode on',
    platform: host,
    engine: { documents: { a: local() } },
    steps: [start, contract, docs('save', undefined, { mode: 'rewrite' })],
  },
  {
    name: 'what-a-save-runs',
    covers:
      'what a plugin wraps around the read, then the hand-over, then what follows a save; a download runs the same around its read, and nothing after it',
    platform: host,
    settings: { saveFile: uploading },
    plugins: [logging('outer'), logging('inner')],
    engine: { documents: { a: local() } },
    steps: [start, contract, docs('save'), settle('upload'), docs('download')],
  },
  {
    name: 'a-save-file-reads-the-document-again',
    covers: 'lets a saveFile read the document again, as part of the same save',
    platform: host,
    settings: {
      saveFile: app('saveFile', {
        defer: 'upload',
        calls: [call('download', 'a')],
      }),
    },
    plugins: [logging('p')],
    engine: { documents: { a: local() } },
    steps: [
      start,
      contract,
      edit('a'),
      docs('save'),
      fail('upload', 'offline'),
      unsaved,
      docs('save'),
      settle('upload'),
      unsaved,
      edit('a'),
      docs('download'),
      unsaved,
    ],
  },
  {
    name: 'a-download-during-a-save',
    covers: 'a download during a save is settled at its end: saved with it when the file is stored',
    platform: host,
    settings: { saveFile: uploading },
    plugins: [logging('p')],
    engine: { documents: { a: local(reads(4)) } },
    steps: [
      start,
      contract,
      edit('a'),
      docs('save'),
      edit('a'),
      docs('download', 'a'),
      unsaved,
      settle('upload'),
      unsaved,
      edit('a'),
      docs('save'),
      docs('download', 'a'),
      edit('a'),
      settle('upload'),
      unsaved,
    ],
  },
  {
    name: 'a-download-that-ends-after-the-save',
    covers: 'a download that ends after the save does counts on its own when the save worked',
    platform: host,
    settings: { saveFile: uploading },
    engine: { documents: { a: local([...reads(1), { path: 'download', defer: 'read' }]) } },
    steps: [
      start,
      contract,
      edit('a'),
      docs('save'),
      edit('a'),
      docs('download', 'a'),
      settle('upload'),
      unsaved,
      settle('read', nth(2)),
      unsaved,
    ],
  },
  {
    name: 'a-download-that-ends-after-the-document-closed',
    covers:
      'a download that ends after the document closed leaves the one opened with its id unsaved',
    platform: host,
    settings: { saveFile: uploading },
    engine: { documents: { a: local([...reads(1), { path: 'download', defer: 'read' }]) } },
    steps: [
      start,
      contract,
      edit('a'),
      docs('save', 'a'),
      docs('download', 'a'),
      settle('upload'),
      docs('close', 'a'),
      contract,
      edit('a'),
      unsaved,
      settle('read', nth(1)),
      unsaved,
    ],
  },
  {
    name: 'a-follow-up-that-fails',
    covers: 'a follow-up that fails is reported, and the others still run: the file is stored',
    platform: host,
    plugins: [
      logging('first'),
      logging('second', { rejects: { name: 'Error', message: 'did-save failed' } }),
    ],
    engine: { documents: { a: local() } },
    steps: [start, contract, edit('a'), docs('save'), unsaved],
  },
  {
    name: 'a-save-that-fails',
    covers:
      'rejects when saveFile fails, and the changes stay unsaved; leaves the next save free to run',
    platform: host,
    settings: {
      saveFile: app('saveFile', {
        seq: [{ rejects: { name: 'Error', message: 'the server said no' } }, {}],
      }),
    },
    plugins: [logging('p')],
    engine: { documents: { a: local() } },
    steps: [start, contract, edit('a'), docs('save'), unsaved, docs('save'), unsaved],
  },
  {
    name: 'a-save-the-user-cancels',
    covers: 'is cancelled when saveFile rejects with an AbortError, and nothing is reported',
    platform: host,
    settings: { saveFile: app('saveFile', { rejects: closedByUser }) },
    plugins: [logging('p')],
    engine: { documents: { a: local() } },
    steps: [start, contract, edit('a'), docs('save'), unsaved],
  },
  {
    name: 'a-saver-that-goes-while-the-file-is-made',
    covers: 'is refused, and the next download is one of its own',
    settings: { saveFile: app('saveFile') },
    plugins: [logging('p')],
    engine: {
      documents: {
        a: local([
          { path: 'download', defer: 'read', times: 1 },
          { path: 'download', value: PDF },
        ]),
      },
    },
    steps: [
      start,
      contract,
      edit('a'),
      docs('save'),
      change({ saveFile: null }),
      settle('read', PDF),
      unsaved,
      docs('download'),
      unsaved,
    ],
  },
  {
    name: 'a-change-while-the-file-is-on-its-way',
    covers: 'stay on for a change made while the file is on its way',
    platform: host,
    settings: { saveFile: uploading },
    engine: { documents: { a: local() } },
    steps: [
      start,
      contract,
      edit('a'),
      docs('save'),
      unsaved,
      edit('a'),
      settle('upload'),
      unsaved,
      docs('save'),
      settle('upload'),
      unsaved,
    ],
  },
  {
    name: 'a-change-what-follows-the-save-makes',
    covers: 'stay on for a change what follows the save makes',
    platform: host,
    plugins: [logging('p', { defer: 'followed' })],
    engine: { documents: { a: local() } },
    steps: [start, contract, docs('save'), edit('a'), settle('followed'), unsaved],
  },
  {
    name: 'two-saves-of-one-document',
    covers: 'run one after the other, the second with the newest changes',
    platform: host,
    settings: { saveFile: uploading },
    engine: { documents: { a: local(reads(2)) } },
    steps: [
      start,
      contract,
      edit('a'),
      docs('save'),
      edit('a'),
      docs('save'),
      settle('upload'),
      settle('upload'),
      unsaved,
    ],
  },
  {
    name: 'two-saves-across-a-reopen',
    covers: 'run one after the other when the document closed and opened again in between',
    platform: host,
    settings: { saveFile: uploading },
    engine: { documents: { a: local() } },
    steps: [
      start,
      contract,
      edit('a'),
      docs('save', 'a'),
      docs('close', 'a'),
      contract,
      edit('a'),
      docs('save', 'a'),
      settle('upload'),
      unsaved,
      settle('upload'),
      unsaved,
    ],
  },
  {
    name: 'saves-of-two-documents',
    covers: 'don’t wait for another document’s',
    platform: host,
    settings: { saveFile: app('saveFile', { seq: [{ defer: 'upload' }, {}] }) },
    engine: { documents: { a: local(), b: local() } },
    steps: [
      start,
      contract,
      open(bytes('b')),
      docs('save', 'a'),
      docs('save', 'b'),
      settle('upload'),
    ],
  },
  {
    name: 'stopping-a-save-that-waits',
    covers: 'a signal stops one that waits for its turn, and the one after it still runs',
    platform: host,
    settings: { saveFile: app('saveFile', { seq: [{ defer: 'upload' }, {}] }) },
    engine: { documents: { a: local() } },
    steps: [
      start,
      contract,
      docs('save'),
      docs('save', undefined, cancellable('waiting')),
      docs('save'),
      cancel('waiting'),
      settle('upload'),
    ],
  },
  {
    name: 'stopping-a-save-whose-file-is-made',
    covers: 'a signal stops one whose file is being made, and nothing is saved',
    platform: host,
    engine: { documents: { a: local([{ path: 'download', defer: 'read' }]) } },
    steps: [start, contract, docs('save', undefined, cancellable('making')), cancel('making')],
  },
  {
    name: 'a-signal-once-the-file-is-handed-over',
    covers: 'a signal changes nothing once saveFile has the file',
    platform: host,
    settings: { saveFile: uploading },
    engine: { documents: { a: local() } },
    steps: [
      start,
      contract,
      edit('a'),
      docs('save', undefined, cancellable('late')),
      cancel('late'),
      settle('upload'),
      unsaved,
    ],
  },
  {
    name: 'closing-stops-a-save-whose-file-is-made',
    covers: 'closing the document stops one whose file is being made',
    platform: host,
    engine: { documents: { a: local([{ path: 'download', defer: 'read' }]) } },
    steps: [start, contract, docs('save'), docs('close', 'a')],
  },
  {
    name: 'closing-lets-a-handed-over-save-end',
    covers: 'closing the document while the file is on its way lets the save end',
    platform: host,
    settings: { saveFile: uploading },
    plugins: [logging('p')],
    engine: { documents: { a: local() } },
    steps: [start, contract, docs('save'), docs('close', 'a'), settle('upload')],
  },
];

/** `options` with a signal a later {@link cancel} step fires. */
function cancellable(name: string) {
  return { signal: { $signal: { name } } };
}
function cancel(name: string): Step {
  return { op: 'cancel', signal: name };
}

export const suites: Suite[] = [
  {
    kind: 'scenario',
    file: 'kernel/reopen.json',
    describes:
      'packages/core/main: opening the id of a document that is still closing, onIdChanged, and one onActiveChanged for one change.',
    cases: reopenCases,
  },
  {
    kind: 'scenario',
    file: 'kernel/scope.json',
    describes: "packages/core/main: the documents capability from inside a document's scope.",
    cases: scopeCases,
  },
  {
    kind: 'scenario',
    file: 'kernel/platform.json',
    describes:
      "packages/core/main: the platform capability, the host's way and the app's own functions.",
    cases: platformCases,
  },
  {
    kind: 'scenario',
    file: 'kernel/save.json',
    describes: 'packages/core/main: documents.save().',
    cases: saveCases,
  },
];
