/**
 * The form plugin's layer of upstream #1166 to #1183 (2026-11-30 catch-up, CU-C6b): who fields
 * are for (the design assignment, `canAssign`, `assign`), what they are for (purposes, their
 * labels, placeholders, the day of signing's hint), the boxes' dress (`yours`, tints, `hasMark`,
 * image boxes), `prefill`, a date field's own check without JavaScript, `validateValues` in a
 * realm of its own (#1181), `setButtonImage`, the design tools (`form-design`, `isDesigning`,
 * `getLayerMode`) and the field tools (`form-image`, `signer-`, the `tools` setting). Every case
 * drives the shipping plugin.
 */
import type { ChangeItem, DocumentEvent, FormField } from '@embedpdf/engine-core/runtime';
import type { PluginSpec, ScenarioCase, Step } from '../scenario';
import type { ScenarioSuite } from '../vectors';
import type { ResponseSpec } from '../fake-engine';
import {
  scenario,
  call,
  text,
  checkbox,
  combobox,
  signature,
  pushbutton,
  row,
  placed,
  ref,
  pr,
  snapshot,
  apply,
  fieldAnswer,
  valuesAnswer,
  mutationMeta,
  fnSpec,
  ix,
  tool,
  sample,
  settle,
  LOCAL,
} from './form-live-fixtures';
import { PNG } from './annotation-live-fixtures';
import { formScenario, js, tree } from './form-script-fixtures';
import type {
  ScriptEventOutput,
  ScriptOutput,
  ScriptValue,
} from '../../../../packages/core/acrojs/src/index';

const BOX = { x: 10, y: 20, width: 100, height: 24 };
const at = (y: number, height = 24) => ({ ...BOX, y, height });
const pointer = (phase: string, x: number, y: number): Step =>
  ix('dispatchPointer', [sample(phase, x, y)]);
const click = (x: number, y: number): Step[] => [pointer('down', x, y), pointer('up', x, y)];

/** One change of several `forms.update` items, each field's own fact. */
const updatesAnswer = (n: number, fields: FormField[]) => {
  const meta = mutationMeta(n, fields);
  const items = fields.map(
    (field) => ({ type: 'forms.update', field, widgets: [], meta }) as unknown as ChangeItem,
  );
  const events = fields.map(
    (field, index): DocumentEvent =>
      ({
        type: 'forms.updated',
        field,
        widgets: [],
        meta,
        origin: { ...LOCAL, transaction: { id: meta.opId, index, count: fields.length } },
      }) as unknown as DocumentEvent,
  );
  return { value: { items, meta }, events };
};

const DESIGNER = (groups: string[]) => ({
  rawScope: [
    'doc.open',
    'doc.forms.read',
    'doc.forms.fill',
    'doc.forms.modify',
    ...groups.map((group) => `fields:set-group:group=${group}`),
  ],
});
const EVERY_GROUP = {
  rawScope: [
    'doc.open',
    'doc.forms.read',
    'doc.forms.fill',
    'doc.forms.modify',
    'fields:set-group:all',
  ],
};

const SELLER = text(1, 'seller_name', 'Sam', { groupId: 'seller' });
const BUYER = text(2, 'buyer_name', '', { groupId: 'buyer', required: true });
const NOBODY = text(3, 'notes', 'n');
const SIGN = signature(4, 'sign');
const GROUPED = snapshot(
  [SELLER, BUYER, NOBODY, SIGN],
  [
    row(101, SELLER.ref, 1, at(20)),
    row(102, BUYER.ref, 1, at(60)),
    row(103, NOBODY.ref, 1, at(100)),
    row(104, SIGN.ref, 1, at(140), { fieldKind: 'signature' }),
  ],
);

const ANYONE = { kind: 'anyone' } as const;
const UNASSIGNED = { kind: 'unassigned' } as const;

// ── boxes and their dress ─────────────────────────────────────────────────────

const NAME = text(1, 'name', '', { purpose: 'name', required: true });
const PET = text(2, 'pet', '', { placeholder: 'Your pet' });
const REFERENCE = text(3, 'reference', '', { assignment: ANYONE });
const SIGNED_ON = text(4, 'signed_on', '', {
  purpose: 'date-signed',
  readOnly: true,
  required: true,
  format: { kind: 'date', pattern: 'yyyy-mm-dd' },
});
const SIG = signature(5, 'sig', { purpose: 'signature', required: true });
const PHOTO = pushbutton(6, 'photo', { takesImage: true, required: true });
const GO = pushbutton(7, 'go');
const BUYERS = text(8, 'buyers', 'x', { groupId: 'buyer' });
const PICKED = combobox(9, 'picked', 'g', { purpose: 'organization' });
const DRESSED = snapshot(
  [NAME, PET, REFERENCE, SIGNED_ON, SIG, PHOTO, GO, BUYERS, PICKED],
  [
    row(101, NAME.ref, 1, at(20)),
    row(102, PET.ref, 1, at(60), { textAlign: 'right' }),
    row(103, REFERENCE.ref, 1, at(100)),
    row(104, SIGNED_ON.ref, 1, at(140)),
    row(105, SIG.ref, 1, at(180, 40), { fieldKind: 'signature', hasMark: true }),
    row(106, PHOTO.ref, 1, at(240, 60), { fieldKind: 'pushbutton', borderStyle: 'beveled' }),
    row(107, GO.ref, 1, at(320), { fieldKind: 'pushbutton' }),
    row(108, BUYERS.ref, 1, at(360)),
    row(109, PICKED.ref, 1, at(400), { fieldKind: 'combobox' }),
  ],
);

// ── prefill ───────────────────────────────────────────────────────────────────

const P_NAME = text(1, 'p_name', '', { purpose: 'name' });
const P_EMAIL = text(2, 'p_email', '', { purpose: 'email' });
const P_ORG = text(3, 'p_org', '', { purpose: 'organization' });
const P_TITLE = text(4, 'p_title', 'Boss', { purpose: 'organization-title' });
const P_DATE = text(5, 'p_date', '', {
  purpose: 'date-signed',
  format: { kind: 'date', pattern: 'mm/dd/yyyy' },
});
const P_ISO = text(6, 'p_iso', '', { purpose: 'date-signed' });
const P_ANYONE = text(7, 'p_anyone', '', { purpose: 'name', assignment: ANYONE });
const P_BOX = checkbox(8, 'p_box', false, { purpose: 'name' });
const P_PET = text(9, 'p_pet', '', { purpose: 'pet' });
const P_THEIRS = text(10, 'p_theirs', '', { purpose: 'email', groupId: 'seller' });
const PREFILL_FORM = snapshot(
  [P_NAME, P_EMAIL, P_ORG, P_TITLE, P_DATE, P_ISO, P_ANYONE, P_BOX, P_PET, P_THEIRS],
  [P_NAME, P_EMAIL, P_ORG, P_TITLE, P_DATE, P_ISO, P_ANYONE, P_BOX, P_PET, P_THEIRS].map(
    (field, index) => row(101 + index, field.ref, 1, at(20 + index * 40)),
  ),
);
const IDENTITY = {
  userId: 'u1',
  displayName: 'Dana Smith',
  email: 'dana@example.com',
  title: 'Buyer',
};
const PREFILLED = [
  { ...P_NAME, value: 'Dana Smith', valueEntry: { kind: 'scalar', value: 'Dana Smith' } },
  {
    ...P_EMAIL,
    value: 'dana@example.com',
    valueEntry: { kind: 'scalar', value: 'dana@example.com' },
  },
  { ...P_DATE, value: '01/01/1970', valueEntry: { kind: 'scalar', value: '01/01/1970' } },
  { ...P_ISO, value: '1970-01-01', valueEntry: { kind: 'scalar', value: '1970-01-01' } },
] as FormField[];

// ── dates without JavaScript ──────────────────────────────────────────────────

const DAY = text(1, 'day', '', { format: { kind: 'date', pattern: 'mm/dd/yyyy' } });
const STORED = text(2, 'stored', '99/99/9999', { format: { kind: 'date', pattern: 'mm/dd/yyyy' } });
const MUST = text(3, 'must', '', { required: true });
const OTHER = text(4, 'other', 'free', { format: { kind: 'other' } });
const DATES = snapshot(
  [DAY, STORED, MUST, OTHER],
  [
    row(101, DAY.ref, 1, at(20)),
    row(102, STORED.ref, 1, at(60)),
    row(103, MUST.ref, 1, at(100)),
    row(104, OTHER.ref, 1, at(140)),
  ],
);
const SCRIPTS_ON_FORM_ONLY: PluginSpec[] = [
  { factory: 'form-live-diagnostics' },
  { factory: 'interaction' },
  { factory: 'form-current', config: { validation: 'scripts' } },
];
const withPlugins = (base: ScenarioCase, plugins: PluginSpec[]): ScenarioCase => ({
  ...base,
  plugins,
});

// ── validateValues in a realm of its own ─────────────────────────────────────

const ev = (value: ScriptValue = null, over: Partial<ScriptEventOutput> = {}) => ({
  rc: true,
  value,
  change: '',
  selStart: 0,
  selEnd: 0,
  ...over,
});
const out = (over: Partial<ScriptOutput> = {}) => ({ output: over });
const AMOUNT = text(1, 'amount', '500', {
  actions: { keystroke: tree(js('AFNumber_Keystroke(2)')), validate: tree(js('check()')) },
});
const NOTE = text(2, 'note', 'hi', { actions: { validate: tree(js('ok()')) } });
const EMPTY = text(3, 'empty', '', { required: true, actions: { validate: tree(js('ok()')) } });
const RULED = snapshot(
  [AMOUNT, NOTE, EMPTY],
  [row(101, AMOUNT.ref, 1, at(20)), row(102, NOTE.ref, 1, at(60)), row(103, EMPTY.ref, 1, at(100))],
);
const ACTIONS_READ: ResponseSpec = {
  path: 'actions.get',
  value: {
    nameTreeScripts: [{ name: 'lib0', action: tree(js('var lib = 1;')) }],
    openAction: null,
    openDestination: null,
  },
};

// ── image fields ──────────────────────────────────────────────────────────────

const WITH_IMAGE: FormField = { ...PHOTO, hasImage: true } as FormField;
const IMAGES = snapshot(
  [NAME, PHOTO, GO],
  [
    row(101, NAME.ref, 1, at(20)),
    row(106, PHOTO.ref, 1, at(240, 60), { fieldKind: 'pushbutton' }),
    row(107, GO.ref, 1, at(320), { fieldKind: 'pushbutton' }),
  ],
);

const placedAnswer = (field: FormField, rect: typeof BOX, over: Record<string, unknown> = {}) =>
  apply(fieldAnswer('forms.create', 1, field, [row(10002, field.ref, 1, rect, over)]));

// ── the signing lens (#1187, CU-C6a) ─────────────────────────────────────────

const valued = (field: FormField, value: string): FormField =>
  ({ ...field, value, valueEntry: { kind: 'scalar', value } }) as FormField;
/** An `apply` for one value, answered when `label` settles. */
const deferred = (answer: { value: unknown; events: unknown }, label: string): ResponseSpec =>
  ({ path: 'apply', times: 1, defer: label, events: answer.events }) as ResponseSpec;
const refusedWrite = (): ResponseSpec => ({
  path: 'apply',
  times: 1,
  error: { name: 'EngineError', message: 'intended refusal', code: 'Refused' },
});
const download: Step = { op: 'call', target: 'documents', method: 'download', args: ['a'] };

const SD_US = text(1, 'sd_us', '', {
  purpose: 'date-signed',
  format: { kind: 'date', pattern: 'mm/dd/yyyy' },
});
const SD_ISO = text(2, 'sd_iso', '1970-01-01', { purpose: 'date-signed' });
const SD_ANYONE = text(3, 'sd_anyone', '', { purpose: 'date-signed', assignment: ANYONE });
const SD_GROUP = text(4, 'sd_group', '', { purpose: 'date-signed', groupId: 'seller' });
const SD_BOX = checkbox(5, 'sd_box', false, { purpose: 'date-signed' });
const SD_NAME = text(6, 'sd_name', '', { purpose: 'name' });
const SD_OLD = text(7, 'sd_old', '12/31/1969', {
  purpose: 'date-signed',
  format: { kind: 'date', pattern: 'mm/dd/yyyy' },
});
const SIGNING_DAY = snapshot(
  [SD_US, SD_ISO, SD_ANYONE, SD_GROUP, SD_BOX, SD_NAME, SD_OLD],
  [SD_US, SD_ISO, SD_ANYONE, SD_GROUP, SD_BOX, SD_NAME, SD_OLD].map((field, index) =>
    row(101 + index, field.ref, 1, at(20 + index * 40)),
  ),
);
const SIGNING_SECURITY = {
  security: {
    allows: ['doc.forms.read', 'doc.forms.fill', 'doc.forms.modify'],
    allowsField: { fill: true },
    identity: IDENTITY,
  },
};

const cases: ScenarioCase[] = [
  scenario(
    'set-signing-date-writes-today-into-the-own-date-fields',
    "setSigningDate (#1187) writes today's date into the session's own date-signed fields whatever they hold, in each field's own date pattern else ISO's, as one change: an empty one and one that holds another day. One that holds today's date already is skipped as filled, one anyone fills in as for-anyone; a field of a group the session may fill in is written too; another kind of field and another purpose are left out. A second call the same day writes nothing.",
    [
      call('onValueChanged', [fnSpec('valueChanged')]),
      call('setSigningDate'),
      call('setSigningDate'),
    ],
    SIGNING_DAY,
    [
      apply(
        valuesAnswer(1, [
          valued(SD_US, '01/01/1970'),
          valued(SD_GROUP, '1970-01-01'),
          valued(SD_OLD, '01/01/1970'),
        ]),
      ),
    ],
    SIGNING_SECURITY,
  ),
  scenario(
    'set-signing-date-reports-a-refused-write',
    'A write of the day of signing the engine refuses is in failed, each field with the error, and nothing is written.',
    [call('setSigningDate')],
    SIGNING_DAY,
    [refusedWrite()],
    SIGNING_SECURITY,
  ),
  scenario(
    'set-signing-date-without-a-date-field-writes-nothing',
    'A form with no field for the day of signing has nothing to write: nothing is applied, skipped or failed, and the engine is not asked.',
    [call('setSigningDate')],
    snapshot([SD_NAME], [row(106, SD_NAME.ref, 1, at(20))]),
    [],
    SIGNING_SECURITY,
  ),
  withPlugins(
    scenario(
      'validate-confirmed-checks-the-form-the-engine-holds',
      'validateConfirmed (#1187) reads the form from the engine for the check, with none of the pending changes in it: a required field filled by a write still on its way is missing there, and a value its own date rule refuses is invalid. It answers the snapshot it read; validateValues checks the form as it shows once the write is answered.',
      [
        call('setValue', [ref(3), { value: 'now' }]),
        call('validateConfirmed'),
        settle('fill', valuesAnswer(1, [valued(MUST, 'now')]).value),
        call('validateValues'),
      ],
      DATES,
      [deferred(valuesAnswer(1, [valued(MUST, 'now')]), 'fill')],
    ),
    SCRIPTS_ON_FORM_ONLY,
  ),
  withPlugins(
    scenario(
      'validate-confirmed-passes-on-a-failed-read',
      'A read of the form the engine refuses rejects validateConfirmed with it, as a PluginError.',
      [call('validateConfirmed')],
      DATES,
      [
        // `scenario` answers the first read (the load) with DATES, once.
        {
          path: 'forms.list',
          error: { name: 'EngineError', message: 'the form is gone', code: 'NotFound' },
        },
      ],
    ),
    SCRIPTS_ON_FORM_ONLY,
  ),
  withPlugins(
    scenario(
      'drafts-are-written-for-a-signing',
      "commitDraftTexts (#1187) writes every field's typed text: text the form takes leaves, text its own rules refuse stays and is told each time, and is asked again while its box may hold the cursor. Once its box was left (commitDraftText) the refusal is told without a write, until its field takes another value, which drops it. A discarded draft is nothing to write. A write that fails keeps a draft whose box may hold the cursor, to be written again, and drops one whose box was left. Who asks while a write is on its way shares it. A download asks about each draft once and leaves a refused one. Leaving the box of refused text whose field took another value since writes nothing.",
      [
        call('onValidationRejected', [fnSpec('validationRejected')]),
        call('draftText', [ref(1), '13/45/2020']),
        call('draftText', [ref(4), 'better']),
        call('commitDraftTexts'),
        call('commitDraftTexts'),
        call('commitDraftText', [ref(1)]),
        call('commitDraftTexts'),
        call('setValue', [ref(1), { value: '1/2/2020' }]),
        call('commitDraftTexts'),
        call('draftText', [ref(1), 'x']),
        call('discardDraftText', [ref(1)]),
        call('commitDraftText', [ref(1)]),
        call('draftText', [ref(4), 'w1']),
        call('commitDraftTexts'),
        call('commitDraftTexts'),
        call('draftText', [ref(4), 'w2']),
        call('commitDraftText', [ref(4)]),
        call('commitDraftTexts'),
        call('draftText', [ref(4), 'w3']),
        call('commitDraftTexts'),
        call('commitDraftText', [ref(4)]),
        call('commitDraftTexts'),
        settle('shared', valuesAnswer(6, [valued(OTHER, 'w3')]).value),
        call('draftText', [ref(1), '99/99/2020']),
        call('commitDraftTexts'),
        call('draftText', [ref(4), 'w4']),
        download,
        call('getValue', [ref(4)]),
        call('commitDraftTexts'),
        call('commitDraftText', [ref(1)]),
        call('setValue', [ref(1), { value: '3/4/2020' }]),
        call('commitDraftText', [ref(1)]),
      ],
      DATES,
      [
        apply(valuesAnswer(1, [valued(OTHER, 'better')])),
        apply(valuesAnswer(2, [valued(DAY, '1/2/2020')])),
        refusedWrite(),
        apply(valuesAnswer(4, [valued(OTHER, 'w1')])),
        refusedWrite(),
        deferred(valuesAnswer(6, [valued(OTHER, 'w3')]), 'shared'),
        apply(valuesAnswer(7, [valued(OTHER, 'w4')])),
        apply(valuesAnswer(8, [valued(DAY, '3/4/2020')])),
        { path: 'download', value: { $bytes: 'JVBERi0xLjcKJSVFT0YK' } },
      ],
    ),
    SCRIPTS_ON_FORM_ONLY,
  ),
  scenario(
    'the-design-assignment-names-who-placed-fields-are-for',
    'getDesignAssignment starts nobody; setDesignAssignment takes a group, anyone with the right to set every group, or nobody, firing onDesignGroupChanged with the group id and the assignment; getDesignGroup reads null for anyone; canAssign asks the engine and says no to a misspelt kind; setDesignAssignment refuses what is no assignment.',
    [
      call('getDesignAssignment'),
      call('onDesignGroupChanged', [fnSpec('designGroupChanged')]),
      call('canAssign', [ANYONE]),
      call('canAssign', [{ kind: 'group', groupId: 'buyer' }]),
      call('canAssign', [UNASSIGNED]),
      call('canAssign', [{ kind: 'nobody' } as never]),
      call('setDesignAssignment', [ANYONE]),
      call('setDesignAssignment', [ANYONE]),
      call('getDesignGroup'),
      call('getDesignAssignment'),
      call('setDesignAssignment', [{ kind: 'nobody' } as never]),
      call('setDesignAssignment', [{ kind: 'group', groupId: 'buyer' }]),
      call('getDesignGroup'),
      call('setDesignGroup', [null]),
      call('getDesignAssignment'),
    ],
    GROUPED,
    [],
    { security: EVERY_GROUP },
  ),
  scenario(
    'anyone-takes-the-right-to-set-every-group',
    'Without fields:set-group:all, canAssign says no to anyone and setDesignAssignment refuses it naming the permission; a group the user may set is taken; a group it may not is refused.',
    [
      call('canAssign', [ANYONE]),
      call('setDesignAssignment', [ANYONE]),
      call('setDesignAssignment', [{ kind: 'group', groupId: 'seller' }]),
      call('setDesignAssignment', [{ kind: 'group', groupId: 'buyer' }]),
      call('getDesignAssignment'),
      call('assign', [[ref(3)], ANYONE]),
      call('getFieldSettings', [ref(3)]),
    ],
    GROUPED,
    [],
    { security: DESIGNER(['buyer']) },
  ),
  scenario(
    'assign-says-who-fills-fields-in-in-one-step',
    'assign gives each field that lacks it the assignment in one change, a field named twice once, and resolves the fields as they are now; one that has it already changes nothing; a signature field is never anyone: invalid-input before anything changes; a field the form lacks is not-found; what is no assignment is invalid-input; moveToGroup is assign with the group.',
    [
      call('onFieldUpdated', [fnSpec('fieldUpdated')]),
      call('assign', [[ref(1), ref(3), ref(1)], ANYONE]),
      call('list'),
      call('assign', [[ref(3)], ANYONE]),
      call('assign', [[ref(4)], ANYONE]),
      call('assign', [[ref(9)], UNASSIGNED]),
      call('assign', [[ref(1)], { kind: 'group' } as never]),
      call('getFieldSettings', [ref(1)]),
      call('getFieldSettings', [ref(4)]),
    ],
    GROUPED,
    [
      apply(
        updatesAnswer(1, [
          { ...SELLER, groupId: null, assignment: ANYONE },
          { ...NOBODY, assignment: ANYONE },
        ]),
      ),
    ],
    { security: EVERY_GROUP },
  ),
  scenario(
    'create-and-update-check-what-a-field-is-for',
    'create and update refuse an assignment the user may not give, a purpose or a placeholder the engine would refuse, a format a field of the kind cannot have, and anyone on a signature field or on the day of signing, each before anything shows; a field that keeps its assignment needs no right.',
    [
      call('create', [{ kind: 'text', name: 'x', assignment: ANYONE }]),
      call('create', [{ kind: 'text', name: 'x', purpose: ' padded' }]),
      call('create', [{ kind: 'text', name: 'x', placeholder: '' }]),
      call('create', [
        { kind: 'checkbox', name: 'x', format: { kind: 'date', pattern: 'yyyy' } } as never,
      ]),
      call('create', [{ kind: 'signature', name: 'x', assignment: ANYONE }]),
      call('update', [ref(1), { assignment: { kind: 'group', groupId: 'seller' } }]),
      call('update', [ref(3), { purpose: 'date-signed', assignment: ANYONE }]),
      call('update', [ref(3), { placeholder: 'trailing ' }]),
      call('update', [ref(3), { assignment: { kind: 'group', groupId: 'seller' } }]),
    ],
    GROUPED,
    [apply(updatesAnswer(1, [SELLER]))],
    { security: DESIGNER(['buyer']) },
  ),
  scenario(
    'boxes-say-what-they-are-for',
    'listPurposes names the seven purposes in English; a box that is yours shows its own placeholder, else its purpose label, centred in a signature and an image field; one with a mark or a value shows none; the day of signing tells its hint; a field anyone fills in reads Anyone and shows the anyone tint; tintColor tints a field in no group; an image field is an image control; validate lists the required fields of yours and never the day of signing; getWidgetAt says whether a box is an image box; the settings panel offers the placeholder, the assignment, the purpose and the format.',
    [
      call('listPurposes'),
      call('listWidgets', [pr(1)]),
      call('updateSettings', [{ fields: { tintColor: '#111111', placeholder: 'red' } }]),
      call('setGroups', [[{ id: 'buyer', label: 'Buyer' }]]),
      call('listWidgets', [pr(1)]),
      call('validate'),
      call('getWidgetAt', [pr(1), { x: 50, y: 260 }]),
      call('getWidgetAt', [pr(1), { x: 50, y: 330 }]),
      call('getFieldSettings', [ref(1)]),
      call('getFieldSettings', [ref(3)]),
      call('getFieldSettings', [ref(5)]),
      call('getFieldSettings', [ref(6)]),
      call('getFieldSettings', [ref(9)]),
      call('focusNext', [{ required: true }]),
      call('focusNext', [{ required: true, empty: true, wrap: true }]),
    ],
    DRESSED,
  ),
  scenario(
    'prefill-fills-the-session-own-empty-fields',
    "prefill writes the identity's name and email address and today's date, in the field's own date pattern else ISO's, as one change; it skips a filled field, a purpose whose source has nothing, and a field anyone fills in; another kind of field, a word it doesn't know and another signer's field are left out.",
    [call('onValueChanged', [fnSpec('valueChanged')]), call('prefill'), call('list')],
    PREFILL_FORM,
    [apply(valuesAnswer(1, PREFILLED))],
    {
      security: {
        allows: ['doc.forms.read', 'doc.forms.fill', 'doc.forms.modify'],
        allowsField: { fill: true },
        identity: IDENTITY,
      },
    },
  ),
  scenario(
    'prefill-without-an-identity-writes-the-day-alone',
    'With no identity, every identity purpose reads no-value, and only the day of signing is written.',
    [call('prefill')],
    PREFILL_FORM,
    [apply(valuesAnswer(1, PREFILLED.slice(2)))],
    { security: { allows: '*', allowsField: { fill: true } } },
  ),
  withPlugins(
    scenario(
      'a-date-field-checks-itself-without-scripts',
      "Without JavaScript and with validation on, a date field's value is checked against its pattern and written with the text it shows; a value that is no date is refused with the keystroke script's words; validateValues lists the required fields, the empty ones, and the values a field's own date rule refuses, and is valid only when both are empty.",
      [
        call('onValidationRejected', [fnSpec('validationRejected')]),
        call('setValue', [ref(1), { value: '1/2/2020' }]),
        call('setValue', [ref(1), { value: '13/45/2020' }]),
        call('validateValues'),
      ],
      DATES,
      [
        apply(
          valuesAnswer(1, [
            {
              ...DAY,
              value: '1/2/2020',
              valueEntry: { kind: 'scalar', value: '1/2/2020' },
            } as FormField,
          ]),
        ),
      ],
    ),
    SCRIPTS_ON_FORM_ONLY,
  ),
  scenario(
    'validate-values-reads-an-unread-form-first',
    'validateValues waits for the form to be read, and with no rule to run lists only the required fields.',
    [call('validateValues')],
    snapshot([MUST], [row(103, MUST.ref, 1, at(100))]),
  ),
  formScenario(
    'validate-values-runs-the-rules-in-a-realm-of-its-own',
    "With JavaScript on, validateValues runs each held field's keystroke and validate scripts in a scratch realm, page order, one realm for the whole check, and says what the refusing rule alerted; an empty field and a rule that accepts are not listed; a second check starts a realm of its own.",
    RULED,
    [call('validateValues'), call('validateValues')],
    [ACTIONS_READ],
    {
      builds: [
        {},
        {
          run: [
            out({ event: ev('500') }),
            out({ event: ev('500') }),
            out({
              event: ev('500', { rc: false }),
              uiEffects: [{ type: 'alert', message: 'Too big', icon: 0 }],
            }),
            out({ event: ev('hi') }),
          ],
        },
      ],
    },
  ),
  scenario(
    'set-button-image-fills-an-image-field',
    'setButtonImage puts a picture in an image field as one change, the box saying it holds one at once; a push button that takes no image and a field that is no push button are invalid-input; a field the form lacks is not-found; null takes the picture out.',
    [
      call('onFieldUpdated', [fnSpec('fieldUpdated')]),
      call('setButtonImage', [ref(7), { source: PNG } as never]),
      call('setButtonImage', [ref(1), null]),
      call('setButtonImage', [ref(99), null]),
      call('setButtonImage', [ref(6), { source: PNG } as never]),
      call('listWidgets', [pr(1)]),
      call('validate'),
    ],
    IMAGES,
    [
      apply({
        value: {
          items: [
            {
              type: 'forms.setButtonImage',
              field: WITH_IMAGE,
              widgets: [],
              meta: mutationMeta(1, [WITH_IMAGE]),
            } as unknown as ChangeItem,
          ],
          meta: mutationMeta(1, [WITH_IMAGE]),
        },
        events: [
          {
            type: 'forms.updated',
            field: WITH_IMAGE,
            widgets: [],
            meta: mutationMeta(1, [WITH_IMAGE]),
            origin: {
              ...LOCAL,
              transaction: { id: mutationMeta(1, [WITH_IMAGE]).opId, index: 0, count: 1 },
            },
          } as unknown as DocumentEvent,
        ],
      }),
    ],
  ),
  scenario(
    'design-mode-is-the-form-design-tools',
    'The form is designed while a tool that carries form-design is active (form-edit and every field tool): isDesigning and getLayerMode say design; a filling tool is fill; any other tool is show.',
    [
      call('isDesigning'),
      call('getLayerMode'),
      tool('form-edit'),
      call('isDesigning'),
      call('getLayerMode'),
      tool('signer-name'),
      call('getLayerMode'),
      tool('square'),
      call('isDesigning'),
      call('getLayerMode'),
      tool('pan'),
      call('getLayerMode'),
    ],
    GROUPED,
    [],
    {},
    true,
  ),
  scenario(
    'a-signer-tool-places-its-field',
    "A signing tool's click places a text field with its purpose, required, and no border or background of its own; an image field tool's click places a push button that takes an image, with no caption; its ghost is the field the tool places.",
    [tool('signer-email'), pointer('move', 100, 100), ...click(100, 100), call('list')],
    snapshot([]),
    [
      placedAnswer(
        text(10001, 'text_1', '', { purpose: 'email', required: true }, [placed(10002)]),
        { x: 20, y: 88, width: 160, height: 24 },
      ),
    ],
    {},
    true,
  ),
  scenario(
    'an-image-tool-places-an-image-field',
    'form-image places a push button that takes an image, shown alone, with no caption; while the design assignment is anyone the signature tool places nothing and the press goes on.',
    [
      tool('form-image'),
      pointer('move', 100, 100),
      ...click(100, 100),
      call('setDesignAssignment', [ANYONE]),
      tool('form-signature'),
      pointer('move', 300, 300),
      ...click(300, 300),
      call('list'),
    ],
    snapshot([]),
    [
      placedAnswer(
        pushbutton(10001, 'pushbutton_1', { takesImage: true }) as FormField,
        { x: 40, y: 55, width: 120, height: 90 },
        { fieldKind: 'pushbutton', layout: 'image' },
      ),
    ],
    { security: EVERY_GROUP },
    true,
  ),
  {
    ...scenario(
      'the-tools-setting-changes-and-adds-field-tools',
      'An entry with a tool id changes that tool; one with extends adds a tool starting from the one it names; the new tool designs the form.',
      [tool('my-date'), call('isDesigning'), call('getLayerMode'), call('getSettings')],
      snapshot([]),
      [],
      {},
      true,
    ),
    plugins: [
      { factory: 'form-live-diagnostics' },
      { factory: 'interaction' },
      { factory: 'annotation-live' },
      {
        factory: 'form-current',
        config: {
          validation: 'none',
          tools: [
            { id: 'form-text', field: { required: true } },
            {
              id: 'my-date',
              extends: 'signer-date-signed',
              clickCreate: { width: 80, height: 20 },
            },
          ],
        },
      },
    ],
  },
  {
    ...scenario(
      'a-tools-entry-that-names-no-tool-is-refused',
      'An entry without extends that names no field tool, and one that extends a tool under the id of one there is, refuse the plugin.',
      [],
      snapshot([]),
    ),
    plugins: [
      { factory: 'form-live-diagnostics' },
      { factory: 'interaction' },
      { factory: 'form-current', config: { tools: [{ id: 'nope' }] } },
    ],
  },
];

export const suites: ScenarioSuite[] = [
  {
    kind: 'scenario',
    file: 'plugins/form-purposes.json',
    describes:
      'The form plugin layer of #1166 to #1183: assignment, purposes, placeholders, the box dress, prefill, own date checks, validateValues in a scratch realm, image fields and the design and field tools.',
    cases,
  },
];
