/**
 * `packages/plugin/annotation` as upstream b220b1d59a has it: the tools that
 * ask for a file after the click ask the viewer, which has the app's
 * `pickFile` or the host's dialog. A document's own provider goes first.
 * Replayed by `crates/plugins/annotation/tests/conformance.rs`.
 */
import type { ScenarioCase, ScenarioCaseBase, Step } from '../scenario';
import type { ResponseSpec } from '../fake-engine';
import type { Suite } from '../vectors';
import { LIVE_ANSWERS } from './annotation-live-answers';
import { boot, call, doc, hydrate, pr, settle, SNAP } from './annotation-live-fixtures';
import { sample, ix, tool } from './annotation-live-inputs';

const PICK = 'packages/plugin/annotation/test/write/click-then-pick.test.ts';
const AT = { x: 100, y: 100 };
const PNG = {
  $file: {
    name: 'approved.png',
    type: 'image/png',
    bytes: {
      $bytes: Buffer.from([
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13, 0x49, 0x48, 0x44, 0x52, 0, 0,
        0, 100, 0, 0, 0, 50,
      ]).toString('base64'),
    },
  },
};
const FILE = {
  $file: { name: 'a.bin', type: 'application/octet-stream', bytes: { $bytes: 'AQID' } },
};
const PLACED = [LIVE_ANSWERS['stamp-prompt-through-the-file-picker']![0]!];
const ATTACHED = [LIVE_ANSWERS['attachment-placement']![0]!];

const plugins = [
  { factory: 'interaction' },
  {
    factory: 'annotation-live',
    config: {
      tools: [{ id: 'image', extends: 'stamp', source: { kind: 'prompt', accept: 'image/png' } }],
    },
  },
];
const picker = (name: string, answer: Record<string, unknown> = { resolves: null }) => ({
  $fn: name,
  ...answer,
});
const platform = (answer?: Record<string, unknown>) => ({
  platform: { pickFile: picker('platform.pickFile', answer) },
});
const place = (at = AT): Step => call('placeAt', [pr(1), at]);
const provide = (provider: unknown): Step => call('setFilePickerProvider', [provider] as never);
const remove = (ref: number): Step => ({ op: 'call', target: { ref }, args: [] });

const picks = (
  name: string,
  test: string,
  steps: Step[],
  host: Pick<ScenarioCaseBase, 'platform' | 'settings'>,
  answers: ResponseSpec[] = [],
): ScenarioCase => ({
  name,
  covers: `${PICK}: ${test}.`,
  plugins,
  ...host,
  engine: { documents: { a: doc([hydrate(), ...answers]) } },
  snapshot: SNAP,
  steps: [...boot, ...steps],
});

const cases: ScenarioCase[] = [
  ...(
    [
      ['stamp', 'stamp'],
      ['image', 'stamp'],
      ['attachment', 'attachment'],
    ] as const
  ).map(([id, kind]) =>
    picks(
      `the-${id}-tool-asks-the-viewer`,
      `'asks the viewer: the ${id} tool for a file of kind ${kind}'`,
      [tool(id), place()],
      platform(),
    ),
  ),
  picks(
    'the-app-is-asked-before-the-host',
    "'asks the viewer', with the app's own pickFile",
    [tool('stamp'), place()],
    { ...platform(), settings: { pickFile: picker('app.pickFile') } },
  ),
  picks(
    'the-picture-lands-where-the-click-was',
    "'puts the picture, or the file, where the click was', the picture",
    [
      tool('stamp'),
      ix('dispatchPointer', [sample('down', 100, 100)]),
      ix('dispatchPointer', [sample('up', 100, 100)]),
      call('selection.getSelected'),
    ],
    platform({ resolves: PNG }),
    PLACED,
  ),
  picks(
    'the-file-lands-where-the-click-was',
    "'puts the picture, or the file, where the click was', the file",
    [tool('attachment'), place({ x: 50, y: 50 })],
    platform({ resolves: FILE }),
    ATTACHED,
  ),
  ...(
    [
      ['another-tool', 'another tool was picked', ['ink'], []],
      [
        'another-tool-and-this-one',
        'another tool was picked, and this one again',
        ['ink', 'stamp'],
        [],
      ],
      ['this-tool-again', 'this tool was picked again', ['stamp'], PLACED],
    ] as const
  ).map(([name, when, then, answers]) =>
    picks(
      `a-late-file-after-${name}`,
      `'places a file that comes after ${when}'`,
      [tool('stamp'), place(), ...then.map(tool), settle('picked', PNG), call('list')],
      platform({ defer: 'picked' }),
      [...answers],
    ),
  ),
  picks(
    'a-pick-that-fails',
    "'says in the console when picking failed, and works again at the next click'",
    [tool('attachment'), place({ x: 50, y: 50 }), place({ x: 50, y: 50 })],
    platform({
      seq: [{ rejects: { name: 'Error', message: 'the drive is offline' } }, { resolves: FILE }],
    }),
    ATTACHED,
  ),
  picks(
    'a-documents-own-provider-goes-first',
    "'goes before the viewer’s, and the viewer’s is back once it is removed'",
    [tool('stamp'), provide(picker('provider')), place(), remove(0), place()],
    platform(),
  ),
  picks(
    'a-null-provider-turns-the-tools-off',
    "'turns the tools off when it is null: the click goes to whatever is under it'",
    [tool('attachment'), provide(null), place(), remove(0), place()],
    platform(),
  ),
  picks(
    'a-provider-removes-only-itself',
    "'removes only itself: one set after it stays'",
    [
      tool('stamp'),
      provide(picker('second')),
      provide(picker('second')),
      remove(0),
      place(),
      remove(1),
      place(),
    ],
    platform(),
  ),
];

export const suites: Suite[] = [
  {
    kind: 'scenario',
    file: 'plugins/annotation-pick.json',
    describes:
      'packages/plugin/annotation: the tools that ask the viewer for a file after the click.',
    cases,
  },
];
