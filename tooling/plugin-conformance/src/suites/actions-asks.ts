/**
 * `packages/plugin/actions` as upstream b220b1d59a has it: who opens a website,
 * shows a message or moves the view when a document asks for it, what may still
 * move the view while the document opens, its start-up scripts, and its save
 * actions around `documents.save()`. Replayed by
 * `crates/plugins/actions/tests/conformance.rs`.
 *
 * A case names the upstream test it stands for in `covers`.
 */
import type { ScriptUiEffect } from '../../../../packages/core/acrojs/src/index';
import type {
  ActionOrigin,
  ActionPolicy,
  ActionPolicyDecision,
} from '../../../../packages/plugin/actions/src/contract';
import type {
  ScriptSurfaceResult,
  StartedBy,
} from '../../../../packages/plugin/actions/src/host-contract';
import type { PlatformSpec, ScenarioCase, ScenarioCaseBase, Step } from '../scenario';
import type { Suite } from '../vectors';
import {
  activateCurrent,
  annotationCurrent,
  boot,
  cap,
  dispatch,
  docEngine,
  fail,
  fnSpec,
  lifecycleAnnot,
  listenCurrent,
  OFF,
  open,
  reg,
  reportCurrent,
  settle,
  snap,
  start,
  surface,
} from './actions';
import * as current from './actions-current-fixtures';

const A = 'https://a.test';
const platform: PlatformSpec = {
  addresses: { [A]: A, 'www.acme.com': 'https://www.acme.com' },
  alert: fnSpec('platform.alert'),
};
/** The functions the app gave the viewer. */
const settings = { openUri: fnSpec('app.openUri'), alert: fnSpec('app.alert') };
const viewers = [
  { who: 'browser', over: { platform } },
  { who: 'app', over: { platform, settings } },
] as const;

const website = (uri = A) => cap('execute', current.tree(current.uri(uri)), current.USER);
const opens = (name: string) => cap('setUiAdapter', { openUri: fnSpec(`${name}.openUri`) });
const remove = (ref: number): Step => ({ op: 'call', target: { ref }, args: [] });
const listeners = [listenCurrent(), listenCurrent('onScriptDiagnosticReported')];
const REFUSED = ['javascript:alert(1)', 'file:///etc/passwd', 'acme:open', '/account', ''];

const alert = (message: string, title?: string): ScriptUiEffect => ({
  type: 'alert',
  message,
  icon: 0,
  ...(title === undefined ? {} : { title }),
});
const HELLO = alert('Hello', 'Form');
const PAGE: ScriptUiEffect = { type: 'goToPage', pageIndex: 2 };
/** What a script asks for, as the script engine hands it over. */
const asks = (effect: ScriptUiEffect, over: Partial<ScriptSurfaceResult> = {}) =>
  surface({ uiEffects: [effect], event: { type: 'activate' }, ...over });
const OPENING = { type: 'document', event: 'open' } as const;
/** The ways a document says something nobody asked for. */
const UNASKED: Partial<ScriptSurfaceResult>[] = [
  { origin: 'lifecycle', phase: 'user', event: OPENING },
  { origin: 'lifecycle', phase: 'boot', event: OPENING },
  { origin: 'user', phase: 'boot' },
];
const navigator = (answer = true) =>
  cap('registerPageNavigator', fnSpec('stage.goToPage', { returns: answer }));
const always = (kind: keyof ActionPolicy, decision: ActionPolicyDecision) => ({
  policy: { [kind]: { user: decision, hover: decision, lifecycle: decision } },
});
const origins: ActionOrigin[] = ['user', 'hover', 'lifecycle'];

type Draft = Omit<ScenarioCaseBase, 'plugins' | 'engine' | 'steps'> & {
  readonly steps: Step[];
  readonly config?: Parameters<typeof current.plugins>[0];
  readonly engine?: ScenarioCase['engine'];
};
/** One open document whose opening actions are off, unless the case says otherwise. */
const scenario = ({ config, engine, steps, ...rest }: Draft): ScenarioCase => ({
  platform,
  ...rest,
  plugins: current.plugins({ ...OFF, ...config }),
  engine: engine ?? current.engineWith(),
  steps: [...boot, ...listeners, ...steps],
  snapshot: snap,
});

const askCases: ScenarioCase[] = [
  ...viewers.map(({ who, over }) =>
    scenario({
      name: `a-website-opens-with-the-${who}`,
      covers:
        "who opens a website: the browser, with nothing installed; the app's openUri when the viewer has one",
      ...over,
      steps: [website()],
    }),
  ),
  scenario({
    name: 'a-website-without-a-platform',
    covers: 'A host that gave no platform opens nothing: every address is one that must not open.',
    platform: undefined,
    steps: [website(), opens('adapter'), website()],
  }),
  scenario({
    name: 'the-adapter-opens-before-the-viewers-open-uri',
    covers: "is the app's adapter for the document before the viewer's openUri",
    settings,
    steps: [opens('adapter'), website(), remove(2), website()],
  }),
  scenario({
    name: 'an-adapter-without-open-uri',
    covers: 'is the viewer when the adapter has no openUri',
    steps: [cap('setUiAdapter', { alert: fnSpec('adapter.alert') }), website()],
  }),
  scenario({
    name: 'the-newest-adapter-that-opens',
    covers:
      'is the newest of several adapters that has an openUri, and the one before once it goes',
    steps: [
      opens('first'),
      opens('second'),
      cap('setUiAdapter', { alert: fnSpec('third.alert') }),
      website(),
      remove(3),
      website(),
    ],
  }),
  ...viewers.map(({ who, over }) =>
    scenario({
      name: `an-address-that-must-not-open-with-the-${who}`,
      covers: 'reaches no adapter, no function and no browser, and the action says blocked',
      ...over,
      steps: [...REFUSED.map(website), opens('adapter'), ...REFUSED.map(website)],
    }),
  ),
  scenario({
    name: 'the-adapter-gets-the-whole-address',
    covers: 'is said in full to the adapter when it may open',
    steps: [opens('adapter'), website('www.acme.com')],
  }),
  ...viewers.flatMap(({ who, over }) => [
    scenario({
      name: `a-message-shows-in-the-${who}`,
      covers: "shows in the browser, or in the app's alert, with nothing installed",
      ...over,
      steps: [asks(HELLO), asks(alert('No title'))],
    }),
    scenario({
      name: `a-message-nobody-asked-for-with-the-${who}`,
      covers:
        "is left out when nobody asked for it, and says so; shows though nobody asked for it, when the rules allow that; still reaches the document's handler",
      ...over,
      steps: [
        ...UNASKED.map((when) => asks(HELLO, when)),
        cap('updateSettings', { policy: { alert: { lifecycle: 'allow' } } }),
        ...UNASKED.map((when) => asks(HELLO, when)),
        cap('resetSettings'),
        cap('setUiAdapter', { alert: fnSpec('adapter.alert') }),
        ...UNASKED.map((when) => asks(HELLO, when)),
      ],
    }),
  ]),
  scenario({
    name: 'a-message-for-the-documents-handler',
    covers: "shows in the document's handler alone when it has one",
    settings,
    steps: [cap('setUiAdapter', { alert: fnSpec('adapter.alert') }), asks(HELLO)],
  }),
  scenario({
    name: 'a-page-a-script-goes-to',
    covers: "is where the Stage goes, with nothing installed; nobody's without a Stage",
    steps: [
      asks(PAGE),
      navigator(),
      asks(PAGE),
      asks(PAGE, { origin: 'lifecycle', view: 'opening' }),
      remove(2),
      asks(PAGE),
    ],
  }),
  scenario({
    name: 'a-page-the-stage-leaves-alone',
    covers: 'says it was left alone when the Stage shows a page someone chose',
    steps: [navigator(false), asks(PAGE, { origin: 'lifecycle', view: 'opening' })],
  }),
  scenario({
    name: 'a-start-up-script-a-click-started-goes-nowhere',
    covers: "is not where a document's start-up script goes once a click started it",
    steps: [navigator(false), asks(PAGE, { phase: 'boot' })],
  }),
  scenario({
    name: 'a-page-for-the-documents-handler',
    covers: "is the document's handler's when it has one",
    steps: [navigator(), cap('setUiAdapter', { goToPage: fnSpec('adapter.goToPage') }), asks(PAGE)],
  }),
  ...(
    [
      ['alert', alert('Hello')],
      ['goto', PAGE],
    ] as const
  ).map(([kind, effect]) =>
    scenario({
      name: `the-${kind}-rule-decides-for-every-origin`,
      covers: `the rule for what a script asks: '${kind}' decides for every origin; a change applies to the next request`,
      steps: [
        navigator(),
        ...(['allow', 'adapter', 'report', 'block'] as const).flatMap((decision) => [
          cap('updateSettings', always(kind, decision)),
          ...origins.map((origin) => asks(effect, { origin })),
        ]),
      ],
    }),
  ),
  ...(['allow', 'report', 'block'] as const).map((decision) =>
    scenario({
      name: `the-goto-rule-${decision}-for-the-cursor`,
      covers:
        "'goto' says whether the cursor may take the view with it, and says that it stopped one as it says that of any page move",
      config: always('goto', decision),
      steps: [
        cap(
          'registerFormFocus',
          // The form asks for a field that isn't in view.
          fnSpec('form.focus', { returns: decision === 'allow', asks: 'mayMoveView' }),
        ),
        asks({ type: 'focusField', field: 'email' }),
      ],
    }),
  ),
  scenario({
    name: 'the-goto-rule-and-a-field-in-view',
    covers: 'but not for a field in view, which moves nothing',
    config: always('goto', 'report'),
    steps: [
      cap('registerFormFocus', fnSpec('form.focus', { returns: true })),
      asks({ type: 'focusField', field: 'email' }),
    ],
  }),
  scenario({
    name: 'the-rules-leave-the-documents-handler-alone',
    covers: "leaves the document's handler alone: it gets every request and decides itself",
    config: { policy: { alert: { user: 'block' }, goto: { user: 'block' } } },
    steps: [
      cap('setUiAdapter', { alert: fnSpec('adapter.alert'), goToPage: fnSpec('adapter.goToPage') }),
      asks(HELLO),
      asks(PAGE),
    ],
  }),
  scenario({
    name: 'no-adapter-turns-the-viewers-way-off',
    covers: "setUiAdapter(null) turns the viewer's own way off, and on again with what it returns",
    steps: [
      navigator(),
      opens('adapter'),
      cap('setUiAdapter', null),
      website(),
      asks(HELLO),
      asks(PAGE),
      remove(4),
      website(),
      asks(HELLO),
      opens('later'),
      website(),
    ],
  }),
  scenario({
    name: 'no-adapter-leaves-the-apps-functions',
    covers: 'setUiAdapter(null) leaves the functions the app gave the viewer',
    settings,
    steps: [cap('setUiAdapter', null), website(), asks(HELLO)],
  }),
  scenario({
    name: 'an-adapter-after-no-adapter',
    covers: 'setUiAdapter(null) lets a handler installed after it run',
    steps: [cap('setUiAdapter', null), opens('adapter'), website()],
  }),
  scenario({
    name: 'a-submit-for-the-forms-listeners',
    covers:
      "A submit goes to the submit handler and to the form's onSubmitted; a listener is enough on its own, and nobody took the submit once the last one left.",
    steps: [
      cap('registerSubmitResolver', fnSpec('resolver', { resolves: SUBMITTED() })),
      cap('registerSubmitAnnouncer', fnSpec('form.onSubmitted', { returns: true })),
      cap('execute', current.tree(current.submit(current.payload())), current.USER),
      cap('setSubmitHandler', fnSpec('submitHandler')),
      cap('execute', current.tree(current.submit(current.payload())), current.USER),
      cap('execute', current.tree(current.submit(current.payload())), current.HOVER),
      remove(4),
      cap('registerSubmitAnnouncer', fnSpec('nobody', { returns: false })),
      cap('execute', current.tree(current.submit(current.payload())), current.USER),
    ],
  }),
];

function SUBMITTED() {
  return {
    url: 'https://home.test/submit',
    method: 'post',
    format: 'fdf',
    flagsRaw: 0,
    entries: [{ name: 'plain', value: 'visible' }],
    origin: 'user',
    event: { type: 'activate' },
  };
}

// ── what a script's trigger counts for, and the document's opening ──────────────

const linked = current.engineWith({
  responses: [
    current.annotations(1, [
      lifecycleAnnot(1, 5, {
        activate: current.tree(current.named('click')),
        cursorEnter: current.tree(current.named('hover')),
      }),
    ]),
  ],
});
const click = activateCurrent(1, current.aref(1, 5));
const startedBy = (trigger: Parameters<typeof dispatch>[0], by: StartedBy) =>
  cap('dispatch', trigger, { startedBy: by });
const threePages = [
  current.page(1, 0, { open: current.tree(current.named('O-1')) }),
  current.page(3, 1),
];
const script = (source: string) => [{ name: 'start', action: current.tree(current.js(source)) }];
const opening = (
  over: Parameters<typeof current.catalog>[0],
  config: Draft['config'] = {},
  javascript: Partial<current.CurrentJavaScript> = {},
): Pick<ScenarioCaseBase, 'plugins' | 'engine'> & { readonly snapshot: string[] } => ({
  plugins: current.plugins({
    ...config,
    javascript: { enabled: true, sandbox: {}, ...javascript },
  }),
  engine: current.engineWith({ pages: threePages, responses: [current.catalog(over)] }),
  snapshot: snap,
});
const shows = [
  ...boot,
  ...listeners,
  listenCurrent('onOpenSequenceCompleted'),
  reg('goto'),
  reg('named'),
  reportCurrent(1, [1], 'programmatic'),
];
const GO_THERE = { openDestination: { kind: 'fit', page: current.pr(3) } } as const;
const START_UP = { nameTreeScripts: script('start();') };

const openingCases: ScenarioCase[] = [
  scenario({
    name: 'a-trigger-a-script-caused',
    covers:
      'a trigger a script caused counts for what started the script, and never for the user, and may do with the view what that script may',
    engine: linked,
    steps: [
      reg('named'),
      dispatch(click),
      startedBy(click, { origin: 'hover' }),
      startedBy(click, { origin: 'lifecycle' }),
      startedBy(annotationCurrent('cursorEnter', 1, current.aref(1, 5)), { origin: 'user' }),
      startedBy(click, { origin: 'lifecycle', view: 'opening' }),
      startedBy(click, { origin: 'lifecycle', view: 'stays' }),
    ],
  }),
  ...(['auto', 'headless'] as const).flatMap((openSequence) =>
    [true, false].map(
      (off): ScenarioCase => ({
        name: `the-pages-own-actions-${openSequence}-${off ? 'without' : 'with'}-the-documents`,
        covers: "with the document's actions off, only the page's own run",
        plugins: current.plugins({ openSequence, triggers: { document: !off } }),
        engine: current.engineWith({
          pages: threePages,
          responses: [
            { path: 'page.annotations.list', defer: 'list', times: 1 },
            current.catalog({}, { defer: 'catalog' }),
          ],
        }),
        steps: [
          start,
          open('a'),
          reg('named'),
          ...(openSequence === 'auto' ? [reportCurrent(1, [1], 'programmatic')] : []),
          ...(off
            ? []
            : [
                settle('catalog', {
                  nameTreeScripts: [],
                  openAction: current.tree(current.named('PrevPage')),
                  openDestination: null,
                }),
              ]),
          settle('list', { annotations: [] }),
          dispatch(current.docEvent('did-save')),
        ],
        snapshot: snap,
      }),
    ),
  ),
  {
    name: 'the-opening-waits-for-a-page-that-shows',
    covers:
      "a document's opening actions wait until the Stage shows a page, and run once, whatever says it first: a page, a click or an adapter",
    ...opening({ openAction: current.tree(current.named('OpenAction')) }),
    platform,
    steps: [
      ...boot,
      listenCurrent('onOpenSequenceCompleted'),
      reg('named'),
      reportCurrent(null, [], 'programmatic', false),
      reportCurrent(null, [], 'programmatic'),
      cap('setUiAdapter', {}),
      website(),
      reportCurrent(null, [], 'programmatic'),
    ],
  },
  {
    name: 'the-opening-at-a-users-first-action',
    covers: "run at a user's first action when there is no Stage",
    ...opening({ openAction: current.tree(current.named('OpenAction')) }),
    platform,
    steps: [...boot, listenCurrent('onOpenSequenceCompleted'), reg('named'), website()],
  },
  ...(
    [
      ['a-destination', GO_THERE],
      ['an-action-that-only-goes-there', { openAction: current.tree(current.goto(3)) }],
    ] as const
  ).map(
    ([what, over]): ScenarioCase => ({
      name: `the-page-of-${what}-shows-before-the-start-up-script`,
      covers:
        'shows the page a destination or an action that only goes there names first, once, and then runs it',
      ...opening({ ...over, ...START_UP }),
      steps: shows,
    }),
  ),
  {
    name: 'the-start-up-script-before-an-action-that-does-more',
    covers: 'runs it before an opening action that does more, which may use its functions',
    ...opening({ openAction: current.tree(current.goto(3, [current.named('more')])), ...START_UP }),
    steps: shows,
  },
  {
    name: 'a-start-up-script-that-fails-to-start',
    covers: 'goes on with the opening action when the script fails to start',
    ...opening(
      { openAction: current.tree(current.named('OpenAction')), ...START_UP },
      {},
      {
        sandbox: { builds: [{ boot: [{ throws: { message: 'no engine' } }] }] },
      },
    ),
    steps: shows,
  },
  {
    name: 'a-start-up-script-that-ran',
    covers: 'says in the result what became of it, though it has no step',
    ...opening(START_UP),
    steps: shows,
  },
  {
    name: 'a-start-up-script-that-broke',
    covers: 'says in the result what became of it, though it has no step: partial when it broke',
    ...opening(
      START_UP,
      {},
      {
        sandbox: {
          builds: [
            {
              boot: [
                { output: { error: { kind: 'exception', message: 'start is not a function' } } },
              ],
            },
          ],
        },
      },
    ),
    steps: shows,
  },
  ...(['report', 'block'] as const).map(
    (lifecycle): ScenarioCase => ({
      name: `a-start-up-script-the-rules-stop-with-${lifecycle}`,
      covers:
        'loads no script engine for a document that may not run it, and says so in the result',
      ...opening(START_UP, { policy: { javascript: { lifecycle } } }),
      steps: shows,
    }),
  ),
  {
    name: 'no-start-up-script-loads-no-engine',
    covers: 'loads no script engine for a document without one',
    ...opening({ openAction: current.tree(current.goto(3)), nameTreeScripts: [] }),
    steps: shows,
  },
  {
    name: 'the-shown-page-for-this-page-num',
    covers: 'keeps this.pageNum with the annotations read for that action while the reader scrolls',
    plugins: current.plugins({
      openSequence: 'off',
      triggers: { page: false, annotation: false },
      javascript: { enabled: true, sandbox: {} },
    }),
    engine: current.engineWith({
      responses: [{ path: 'page.annotations.list', defer: 'list', times: 1 }, current.catalog()],
    }),
    steps: [
      ...boot,
      ...listeners,
      reportCurrent(1, [1], 'user'),
      cap('execute', current.tree(current.js('this.pageNum')), current.USER),
      reportCurrent(2, [2], 'user'),
      settle('list', { annotations: [] }),
      cap('execute', current.tree(current.js('this.pageNum')), current.USER),
    ],
    snapshot: snap,
  },
];

// ── the save actions around documents.save() (doc-events.test.ts) ────────────────

const saves = docEngine(
  { willSave: current.tree(current.js('ws')), didSave: current.tree(current.js('ds')) },
  [{ path: 'download', value: { $bytes: 'JVBERi0=' } }],
);
const save: Step = { op: 'call', target: 'documents', method: 'save', args: ['a'] };
const download: Step = { op: 'call', target: 'documents', method: 'download', args: ['a'] };
const uploading = { saveFile: fnSpec('app.saveFile', { defer: 'upload' }) };

const saveCases: ScenarioCase[] = [
  scenario({
    name: 'a-save-runs-will-save-and-did-save',
    covers:
      'runs /WS with the read, and /DS once the file is saved; a download still runs both around its read',
    engine: saves,
    steps: [reg('javascript'), save, download],
  }),
  scenario({
    name: 'a-link-works-while-the-file-is-on-its-way',
    covers: 'lets a link of the document work while the file is on its way',
    engine: saves,
    settings: uploading,
    steps: [
      reg('javascript'),
      save,
      cap('execute', current.tree(current.js('link')), current.USER),
      settle('upload'),
    ],
  }),
  scenario({
    name: 'the-app-reads-the-document-again-while-it-saves',
    covers: 'lets the app read the document again while it saves it, and runs /DS once, after',
    engine: saves,
    settings: {
      saveFile: fnSpec('app.saveFile', {
        defer: 'upload',
        calls: [{ target: 'documents', method: 'download', args: ['a'] }],
      }),
    },
    steps: [reg('javascript'), save, settle('upload')],
  }),
  scenario({
    name: 'a-save-that-failed-runs-no-did-save',
    covers: 'runs no /DS when the save failed',
    engine: saves,
    settings: uploading,
    steps: [reg('javascript'), save, fail('upload', 'offline')],
  }),
  scenario({
    name: 'a-save-though-its-actions-fail',
    covers: 'saves though /WS and /DS fail',
    engine: saves,
    steps: [reg('javascript', { returns: { status: 'failed', error: 'broke' } }), save],
  }),
];

export const suites: Suite[] = [
  {
    kind: 'scenario',
    file: 'plugins/actions-asks.json',
    describes:
      'packages/plugin/actions: who opens a website, shows a message and moves the view, and the rules for what a script asks.',
    cases: askCases,
  },
  {
    kind: 'scenario',
    file: 'plugins/actions-opening.json',
    describes:
      "packages/plugin/actions: what a script's trigger counts for, the document's opening and its start-up scripts.",
    cases: openingCases,
  },
  {
    kind: 'scenario',
    file: 'plugins/actions-save.json',
    describes: "packages/plugin/actions: a document's /WS and /DS around documents.save().",
    cases: saveCases,
  },
];
