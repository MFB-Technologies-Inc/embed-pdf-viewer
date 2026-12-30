/**
 * `packages/plugin/form` as upstream b220b1d59a has it: who asked for what a
 * document's scripts do. The calculations after a script's change count for
 * what started that script, and so do the focus and blur scripts of the boxes
 * a script moves the cursor between; `onSubmitted` tells the app about a
 * submit. Replayed by `crates/plugins/form/tests/conformance.rs`.
 *
 * Upstream proves this on a real engine and a real script engine. Here the
 * sandbox's answers are written out and the boxes' controls are callbacks, so
 * each case holds one rule of those tests; `covers` names the test.
 */
import type { ScriptOutput, ScriptUiEffect } from '../../../../packages/core/acrojs/src/index';
import type { ActionContext } from '../../../../packages/plugin/actions/src/contract';
import type { StartedBy } from '../../../../packages/plugin/actions/src/host-contract';
import type { ScenarioCase, Step } from '../scenario';
import type { Suite } from '../vectors';
import { call as untypedCall } from './form-current-fixtures';
import {
  act,
  apply,
  byName,
  call,
  fnSpec,
  formScenario,
  js,
  objRef,
  pushbutton,
  ref,
  refused,
  resetAnswer,
  row,
  snapshot,
  text,
  tree,
  valuesAnswer,
  type SandboxSpec,
} from './form-script-fixtures';
import { portrait, stageStep } from './stage-plugin';

const ORIGIN = 'packages/plugin/form/test/script-origin.integration.test.ts';
const SUBMIT = 'packages/plugin/form/test/submit-form.integration.test.ts';

const PAGES = portrait(3);

const USER: StartedBy = { origin: 'user' };
const HOVER: StartedBy = { origin: 'hover' };
const OPENS: StartedBy = { origin: 'lifecycle', view: 'opening' };
const STAYS: StartedBy = { origin: 'lifecycle', view: 'stays' };
const context = (startedBy: StartedBy): ActionContext =>
  startedBy.origin === 'user'
    ? { ...startedBy, source: { kind: 'api' }, event: { type: 'activate' } }
    : startedBy.origin === 'hover'
      ? {
          ...startedBy,
          source: { kind: 'api' },
          event: { type: 'annotation', event: 'cursorEnter' },
        }
      : { ...startedBy, source: { kind: 'api' }, event: { type: 'document', event: 'open' } };

// ── the form: a quantity, a total calculated from it, and a note on page 3 ─────

const BOX = { x: 20, y: 280, width: 200, height: 20 };
const LOW = { ...BOX, y: 330 };
const QUANTITY = text(1, 'quantity', '1');
const TOTAL = text(2, 'total', '2', { actions: { calculate: tree(js('calculate()')) } });
const NOTE = text(3, 'note', '');
/** Each box's focus and blur script, so that the dispatcher runs them and says for whom. */
const HEARS = { focus: tree(js('focus()')), blur: tree(js('blur()')) };
const ROWS = [
  row(101, ref(1), 1, BOX, { actions: HEARS }),
  row(102, ref(2), 1, LOW, { actions: HEARS }),
  row(103, ref(3), 3, BOX, { actions: HEARS }),
];
const QUANTITY_BOX = objRef(101);
const TOTAL_BOX = objRef(102);
const NOTE_BOX = objRef(103, 3);
const FORM = snapshot([QUANTITY, TOTAL, NOTE], ROWS);
const CALCULATED = snapshot([QUANTITY, TOTAL, NOTE], ROWS, [ref(2)]);

// ── what a script asks for ────────────────────────────────────────────────────

const ASKS: ScriptUiEffect[] = [
  { type: 'alert', message: 'asked', icon: 0 },
  { type: 'print' },
  { type: 'goToPage', pageIndex: 1 },
];
const out = (over: Partial<ScriptOutput> = {}) => ({ output: over });
const totalIs = (value: string, uiEffects: ScriptUiEffect[] = []) =>
  out({ formEffects: [{ kind: 'setValue', ref: ref(2), value: { value } }], uiEffects });
const runs = (...run: ReturnType<typeof out>[]): SandboxSpec => ({ builds: [{ run }] });
const QUIET = runs(out());
/**
 * A box's focus or blur script asks for a message and a print. The adapter's `print` is told the
 * origin, so the trace says who moved the cursor. The first run is the document's own scripts.
 */
const heard = out({ uiEffects: ASKS.slice(0, 2) });
const SPEAKS = runs(out(), heard);

const platform = { alert: fnSpec('platform.alert') };
const listen: Step[] = [
  act('onDiagnosticReported', [fnSpec('diagnostic')]),
  act('onScriptDiagnosticReported', [fnSpec('scriptDiagnostic')]),
  act('onExecuted', [fnSpec('executed')]),
  act('setUiAdapter', [{ print: fnSpec('ui.print') }]),
];
const st = (method: string, ...args: unknown[]): Step => stageStep('stage', 'a', method, args);
const show = st('setViewportSize', { width: 800, height: 600 });
const WHERE = st('getCurrentPageIndex');

function scenario(
  name: string,
  covers: string,
  steps: Step[],
  {
    form = FORM,
    responses = [],
    sandbox = SPEAKS,
    actions = {},
    stage = true,
  }: {
    form?: typeof FORM;
    responses?: Parameters<typeof formScenario>[4];
    sandbox?: SandboxSpec;
    actions?: Record<string, unknown>;
    stage?: boolean;
  } = {},
): ScenarioCase {
  const built = formScenario(
    name,
    covers,
    form,
    [...listen, ...(stage ? [show] : []), ...steps],
    responses,
    sandbox,
    false,
    { pages: PAGES },
  );
  return {
    ...built,
    platform,
    plugins: built.plugins!.flatMap((plugin) => {
      if (plugin.factory === 'form-actions-current')
        return [{ ...plugin, config: { ...(plugin.config as object), ...actions } }];
      if (plugin.factory === 'form-current' && stage)
        return [
          { factory: 'stage', config: { viewUnitsPerPoint: 1, scrollBehavior: 'instant' } },
          plugin,
        ];
      return [plugin];
    }),
  };
}

// ── the calculations count for what started them ──────────────────────────────

const changed = (value: string, n = 1) =>
  apply(
    valuesAnswer(
      n,
      [text(1, 'quantity', value), text(2, 'total', '6', { actions: TOTAL.actions })],
      [ROWS[0]!, ROWS[1]!],
    ),
  );
const CHANGES_QUANTITY = [{ kind: 'setValue' as const, ref: ref(1), value: { value: '3' } }];

const calculationCases: ScenarioCase[] = [
  ...(
    [
      [
        'a-document-that-opens',
        OPENS,
        "'a script of the document as it opens, which leaves the page the app chose'",
      ],
      ['a-page-that-shows', STAYS, "'a page that shows'"],
      [
        'a-pointer-that-passes',
        HOVER,
        "'a pointer that passes, though a message still shows, as from the script itself'",
      ],
      ['a-click', USER, "'with a click on a button whose script changes a field'"],
    ] as const
  ).map(([name, startedBy, test]) =>
    scenario(
      `the-calculation-after-a-script-of-${name}`,
      `What the calculation asks for counts for what started the script that changed the field. ${ORIGIN}: ${test}.`,
      [
        call('commitScriptFormEffects', [CHANGES_QUANTITY, startedBy]),
        call('getValue', [ref(2)]),
        WHERE,
      ],
      { form: CALCULATED, sandbox: runs(totalIs('6', ASKS)), responses: [changed('3')] },
    ),
  ),
  scenario(
    'the-calculation-after-a-script-once-the-app-chose-a-page',
    `${ORIGIN}: 'a script of the document as it opens, which leaves the page the app chose'.`,
    [st('goToPage', 2), call('commitScriptFormEffects', [CHANGES_QUANTITY, OPENS]), WHERE],
    { form: CALCULATED, sandbox: runs(totalIs('6', ASKS)), responses: [changed('3')] },
  ),
  ...([OPENS, HOVER, USER] as const).map((startedBy) =>
    scenario(
      `the-calculation-after-a-reset-by-${startedBy.origin}`,
      `A ResetForm hands its whole context on, not only the origin. ${ORIGIN}: 'a reset as the document opens, which leaves the page the app chose'.`,
      [
        st('goToPage', 2),
        call('resetFormAction', [[byName('quantity')], false, context(startedBy)]),
        call('getValue', [ref(2)]),
        WHERE,
      ],
      {
        form: CALCULATED,
        sandbox: runs(totalIs('8', ASKS)),
        responses: [
          apply(resetAnswer(1, [text(1, 'quantity', '4')], [ROWS[0]!])),
          apply(resetAnswer(2, [], [], false)),
        ],
      },
    ),
  ),
  scenario(
    'the-calculation-after-a-value',
    `${ORIGIN}: 'with a value'.`,
    [call('setValue', [ref(1), { value: '3' }]), call('getValue', [ref(2)]), WHERE],
    { form: CALCULATED, sandbox: runs(totalIs('6', ASKS)), responses: [changed('3')] },
  ),
  scenario(
    'the-calculations-again-after-a-refused-value',
    `They count for nobody and leave the view: what the user's value asked for came with the value. ${ORIGIN}: 'the calculations again, after the engine refused a value'.`,
    [
      call('setValue', [ref(1), { value: '3' }]),
      WHERE,
      st('goToPage', 2),
      call('getValue', [ref(1)]),
      call('getValue', [ref(2)]),
      WHERE,
    ],
    {
      form: CALCULATED,
      sandbox: runs(totalIs('6', ASKS), totalIs('2', ASKS)),
      responses: [refused('refused'), changed('1', 2)],
    },
  ),
  scenario(
    'a-policy-that-allows-what-a-document-asks-for',
    `${ORIGIN}: 'a calculation after a script of a document that opens gets all it asks for'.`,
    [call('commitScriptFormEffects', [CHANGES_QUANTITY, OPENS]), WHERE],
    {
      form: CALCULATED,
      sandbox: runs(totalIs('6', ASKS)),
      responses: [changed('3')],
      actions: {
        policy: {
          alert: { lifecycle: 'allow' },
          print: { lifecycle: 'allow' },
          goto: { lifecycle: 'allow' },
        },
      },
    },
  ),
  scenario(
    'a-policy-that-blocks-what-a-value-asks-for',
    `${ORIGIN}: 'the calculation after a value gets nothing it asks for'.`,
    [call('setValue', [ref(1), { value: '3' }]), WHERE],
    {
      form: CALCULATED,
      sandbox: runs(totalIs('6', ASKS)),
      responses: [changed('3')],
      actions: {
        policy: { alert: { user: 'block' }, print: { user: 'report' }, goto: { user: 'block' } },
      },
    },
  ),
];

// ── the cursor a script moves ─────────────────────────────────────────────────

/** A box's control: `focus` takes the cursor. */
const draw = (box: ReturnType<typeof objRef>, name: string, returns = true): Step =>
  untypedCall('attachFocusTarget', [box, { focus: { $fn: `${name}.focus`, returns } }]);
const says = (n: number, box: ReturnType<typeof objRef>, event: 'focus' | 'blur') =>
  call('notifyWidgetEvent', [ref(n), box, event]);
/** `rules.mayMoveView`, asked only for a box out of view. */
const goes = (n: number, startedBy: StartedBy, may = true): Step =>
  untypedCall('focusForScript', [
    ref(n),
    startedBy,
    { mayMoveView: { $fn: 'rules.mayMoveView', returns: may } },
  ]);
const drawn = [draw(QUANTITY_BOX, 'quantity'), draw(TOTAL_BOX, 'total')];
const display = (n: number, value: 'hidden' | 'visible', startedBy: StartedBy) =>
  call('commitScriptFormEffects', [
    [{ kind: 'setDisplay', ref: ref(n), display: value }],
    startedBy,
  ]);
/** The engine took a change of how a box shows; `hidden` is what its row says after it. */
const displayed = (n: number, isHidden: boolean) => {
  const shown = { ...ROWS[0]!, hidden: isHidden };
  return apply(valuesAnswer(n, [QUANTITY], [shown]));
};

const hides = out({
  formEffects: [
    { kind: 'setValue', ref: ref(2), value: { value: '6' } },
    { kind: 'setDisplay', ref: ref(1), display: 'hidden' },
  ],
});

const cursorCases: ScenarioCase[] = [
  scenario(
    'a-document-that-opens-puts-the-cursor-in-a-box',
    `The box's focus script counts for the document; the next move is the user's again. ${ORIGIN}: 'a document that opens puts it in a box', 'a document that opens in a window the user comes to later' and 'and the next move is the user’s again'.`,
    [
      ...drawn,
      goes(1, OPENS),
      says(1, QUANTITY_BOX, 'focus'),
      call('getFocusedField'),
      says(1, QUANTITY_BOX, 'blur'),
      says(2, TOTAL_BOX, 'focus'),
    ],
  ),
  scenario(
    'a-document-that-opens-puts-the-cursor-in-a-late-box',
    `The view goes there; the box takes the cursor when it comes in. ${ORIGIN}: 'a document that opens puts it in a box on a page that comes in later'.`,
    [goes(3, OPENS), WHERE, draw(NOTE_BOX, 'note'), says(3, NOTE_BOX, 'focus')],
  ),
  scenario(
    'a-page-that-shows-moves-no-cursor',
    `What runs while someone reads ('stays') puts the cursor nowhere. ${ORIGIN}: 'the reader stays where they are when the focus script of a box the document put the cursor in puts the cursor in a box on one'.`,
    [...drawn, goes(1, STAYS), goes(3, STAYS), WHERE, call('getFocusedField')],
  ),
  scenario(
    'a-document-that-opens-on-a-page-the-app-chose',
    `${ORIGIN}: 'when a document that opens puts the cursor in a box, on a page the app chose'.`,
    [...drawn, st('goToPage', 2), goes(1, OPENS), WHERE, call('getFocusedField')],
  ),
  scenario(
    'a-pointer-that-passes-moves-the-cursor',
    `Both the box it leaves and the box it enters count for the pointer. ${ORIGIN}: 'a pointer that passes puts it in a box' and 'a pointer that passes takes it out of a box'.`,
    [
      ...drawn,
      says(1, QUANTITY_BOX, 'focus'),
      goes(2, HOVER),
      says(1, QUANTITY_BOX, 'blur'),
      says(2, TOTAL_BOX, 'focus'),
      says(2, TOTAL_BOX, 'blur'),
    ],
  ),
  scenario(
    'a-script-that-asks-for-the-box-the-cursor-is-in',
    `${ORIGIN}: 'a script that asks for the box it is in already changes nothing'.`,
    [
      ...drawn,
      says(1, QUANTITY_BOX, 'focus'),
      goes(1, HOVER),
      says(1, QUANTITY_BOX, 'blur'),
      says(1, QUANTITY_BOX, 'focus'),
    ],
  ),
  scenario(
    'a-control-that-takes-no-cursor-leaves-nothing-behind',
    'A control whose focus() answers false took no cursor, so the next focus is the user’s.',
    [draw(QUANTITY_BOX, 'quantity', false), goes(1, HOVER), says(1, QUANTITY_BOX, 'focus')],
  ),
  scenario(
    'a-pointer-that-passes-hides-the-box',
    `${ORIGIN}: 'a pointer that passes hides the box it is in'.`,
    [
      ...drawn,
      says(1, QUANTITY_BOX, 'focus'),
      display(1, 'hidden', HOVER),
      says(1, QUANTITY_BOX, 'blur'),
    ],
    { responses: [displayed(1, true)] },
  ),
  scenario(
    'a-box-hidden-and-shown-again',
    `${ORIGIN}: 'a box hidden and shown again is one the user leaves'.`,
    [
      ...drawn,
      says(1, QUANTITY_BOX, 'focus'),
      display(1, 'hidden', HOVER),
      display(1, 'visible', HOVER),
      says(1, QUANTITY_BOX, 'blur'),
    ],
    { responses: [displayed(1, true), displayed(2, false)] },
  ),
  scenario(
    'a-calculation-hides-the-box',
    `${ORIGIN}: 'a pointer that passes changes a field, whose calculation hides the box it is in'.`,
    [
      ...drawn,
      says(1, QUANTITY_BOX, 'focus'),
      call('commitScriptFormEffects', [CHANGES_QUANTITY, HOVER]),
      says(1, QUANTITY_BOX, 'blur'),
    ],
    {
      form: CALCULATED,
      sandbox: runs(
        // The document's own scripts, the focus script, the calculation, the blur script.
        out(),
        heard,
        hides,
        heard,
      ),
      responses: [
        apply(
          valuesAnswer(
            1,
            [text(1, 'quantity', '3'), text(2, 'total', '6', { actions: TOTAL.actions })],
            [{ ...ROWS[0]!, hidden: true }, ROWS[1]!],
          ),
        ),
      ],
    },
  ),
  ...(
    [
      ['a-document-that-opens', goes(3, OPENS)],
      ['a-button-they-clicked', goes(3, USER)],
      ['the-app', call('focus', [ref(3)])],
    ] as const
  ).map(([name, ask]) =>
    scenario(
      `a-late-box-after-the-reader-left-asked-for-by-${name}`,
      `${ORIGIN}: 'when ${name.replaceAll('-', ' ')} asked for a box that comes in late'.`,
      [ask, WHERE, st('goToPage', 0), draw(NOTE_BOX, 'note'), WHERE, call('getFocusedField')],
    ),
  ),
  scenario(
    'a-late-box-on-the-page-they-are-on',
    `${ORIGIN}: 'and the cursor still goes into a late box on the page they are on'.`,
    [call('focus', [ref(3)]), st('goToPage', 2), draw(NOTE_BOX, 'note')],
  ),
  scenario(
    'the-rules-are-asked-for-a-box-out-of-view-only',
    `mayMoveView is asked only for a box that isn't in view; a no keeps the view and the cursor. ${ORIGIN}: "'goto' set to 'block' keeps a script's cursor out of a box that isn't in view" and "'goto' lets a script's cursor into a box that is in view, which moves nothing".`,
    [
      ...drawn,
      draw(NOTE_BOX, 'note'),
      st('getCamera'),
      goes(2, USER, false),
      st('getCamera'),
      goes(3, USER, false),
      WHERE,
      goes(3, USER, true),
      WHERE,
    ],
  ),
  scenario(
    'a-script-moves-the-cursor-without-a-stage',
    'With no Stage a drawn box takes the cursor, and one that is not drawn waits for its control.',
    [
      draw(QUANTITY_BOX, 'quantity'),
      goes(1, OPENS, false),
      says(1, QUANTITY_BOX, 'focus'),
      goes(3, HOVER),
      draw(NOTE_BOX, 'note'),
      says(1, QUANTITY_BOX, 'blur'),
      says(3, NOTE_BOX, 'focus'),
    ],
    { stage: false },
  ),
];

// ── onSubmitted ───────────────────────────────────────────────────────────────

const C1 = text(1, 'parent.c1', 'child-one');
const C2 = text(2, 'parent.c2', 'child-two');
const PLAIN = text(3, 'plain', 'visible');
const submitTree = tree({
  type: 'submit-form',
  subtype: 'SubmitForm',
  payload: {
    url: 'https://home.test/parent',
    fields: [byName('parent')],
    exclude: false,
    includeNoValueFields: false,
    format: 'fdf',
    method: 'post',
    submitCoordinates: false,
    includeAppendSaves: false,
    includeAnnotations: false,
    canonicalFormat: false,
    exclNonUserAnnots: false,
    exclFKey: false,
    embedForm: false,
  },
  next: [],
});
const SUBMITS = [C1, C2, PLAIN, pushbutton(4, 'btnParent'), pushbutton(5, 'btnJs')];
const SUBMIT_FORM = snapshot(
  SUBMITS,
  SUBMITS.map((field, index) =>
    row(field.widgets[0]!.objectNumber, field.ref, 1, undefined, {
      fieldKind: field.kind,
      ...(index === 3 ? { actions: { activate: submitTree } } : {}),
      ...(index === 4 ? { actions: { activate: tree(js('this.submitForm({})')) } } : {}),
    }),
  ),
);
const press = (n: number) => call('activateWidget', [objRef(n)]);
const onSubmitted = call('onSubmitted', [fnSpec('submitted')]);
/** What the first `onSubmitted` returns, after the four removers of `listen`. */
const SUBMITTED = 4;
const SCRIPT_SUBMITS = runs(
  out({
    uiEffects: [
      {
        type: 'submitForm',
        url: 'https://home.test/js',
        fieldNames: ['plain'],
        includeEmpty: false,
        format: 'xfdf',
      },
    ],
  }),
);
const submitCases: ScenarioCase[] = [
  scenario(
    'submitted-from-a-button-and-from-a-script',
    `${SUBMIT}: 'gives the answers and what the PDF asks for, from a button and from a script'.`,
    [onSubmitted, press(104), press(105)],
    { form: SUBMIT_FORM, sandbox: SCRIPT_SUBMITS, stage: false },
  ),
  scenario(
    'submitted-until-the-last-listener-left',
    `${SUBMIT}: 'is enough on its own, and nobody took the submit once the last listener left' and 'nobody takes it: the node blocks with no-submit-sink — nothing ever leaves the viewer'.`,
    [
      press(104),
      onSubmitted,
      press(104),
      { op: 'call', target: { ref: SUBMITTED }, args: [] },
      press(104),
    ],
    { form: SUBMIT_FORM, sandbox: QUIET, stage: false },
  ),
  scenario(
    'submitted-beside-a-submit-handler',
    `${SUBMIT}: 'fires as well when the app installed a submit handler, which still gets them'.`,
    [onSubmitted, act('setSubmitHandler', [fnSpec('handler')]), press(104)],
    { form: SUBMIT_FORM, sandbox: QUIET, stage: false },
  ),
  scenario(
    'no-submit-that-the-policy-refuses',
    `${SUBMIT}: "doesn't fire for a submit the policy refuses".`,
    [onSubmitted, press(104)],
    {
      form: SUBMIT_FORM,
      sandbox: QUIET,
      stage: false,
      actions: { policy: { 'submit-form': { user: 'block' } } },
    },
  ),
];

export const suites: Suite[] = [
  {
    kind: 'scenario',
    file: 'plugins/form-asks.json',
    describes:
      'packages/plugin/form as upstream b220b1d59a has it: who the calculations, the focus and blur scripts and a submit count for.',
    cases: [...calculationCases, ...cursorCases, ...submitCases],
  },
];
