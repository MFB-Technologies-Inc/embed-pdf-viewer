/**
 * Emits `vectors/changes/*.json`: the change ops and reads upstream added
 * after 074a190c9, as the worker answers them.
 *
 *   pnpm --filter @embedpdf/tooling-engine-conformance run changes
 *   pnpm --filter @embedpdf/tooling-engine-conformance run changes:check
 *
 * `crates/epdf-engine/tests/change_ops.rs` replays it, and
 * `crates/epdf-engine/tests/signing_flow.rs` replays `signing-flow.json`.
 *
 * | File | Upstream |
 * |---|---|
 * | `viewports.json` | `pages.list` carries each page's `/VP` viewports (726ec2dd6, c7f8d75ff) |
 * | `scale.json` | `pages.setScale` as a change op, and its undo (c7f8d75ff, 65b0f137e) |
 * | `rename.json` | an annotation update's `patch.nm` renames it (756f8e56b) |
 * | `annotation-copy.json` | `annotations.copy` (1481e4556, 9eead5531, 5496eb084) |
 * | `form-copy.json` | `forms.copy` (a390171cc, 2612ae1e1) |
 * | `widget-rename.json` | a widget update's `patch.nm` renames it, held to a free name (756f8e56b) |
 * | `kinds.json` | the version each change kind arrived in (a4805a492) |
 * | `field-purpose-format.json` | a field's purpose and format: reads, writes, undo, copies, rights (833b40015, #1147) |
 * | `field-groups.json` | a new field in no group, `groupId: null`, undo and copies (fce760aeb, #1140) |
 * | `signature-mark.json` | a signature field's mark as a PNG, a JPEG or a PDF, and no mark (fcb69611f, #1145) |
 * | `widget-rotation.json` | a mark in a turned signature field is fitted into its frame (c76603e3f, #1118) |
 * | `anyone-fields.json` | who fills a field in (`assignment`), anyone among them: reads, fill rights, writes by either member, rights, undo, `expect`, copies (b45d916cb, 4c911282d, #1163, #1166, #1171) |
 * | `picture-buttons.json` | a push button's picture and a widget's layout: reads, writes, refusals, undo, rights, new places, copies (7d5691a5a, bfbaac1f2, #1165) |
 * | `field-placeholder.json` | a field's placeholder: reads, writes, refusals, fills, undo, `expect`, copies, rights (#1173) |
 * | `field-locks.json` | a field a signed signature locked: `lockedBy` on a read, a fill refused (#1168, #1180) |
 * | `image-fields.json` | a push button's `takesImage`: reads, writes, refusals, rights, new places, undo, `expect`, copies (#1177) |
 * | `form-repeat.json` | `runFormRepeatConformance.ts` as the worker saw it, a session per document each test opens (#1190) |
 * | `form-prediction.json` | every test of `runFormPredictionConformance.ts` as the worker saw it, one fresh document each (#1177) |
 * | `signing-flow.json` | `runSigningFlowConformance.ts` as the worker saw it, one engine and every document it opens (#1187) |
 *
 * # What is recorded
 *
 * A case is a list of steps against one freshly opened fixture. Each step is
 * one call of the public API (`doc.apply`, `doc.pages.list`, a page's
 * `annotations.list`, `doc.forms.list`), and what it records is what crossed
 * the worker boundary: every request the call sent, and the worker's answer
 * to each, `resolve` with its result or `reject` with its error's code (the
 * two engines word their refusals differently). The worker is what the Rust
 * `Host` replaces, so that is the level the two are compared at.
 *
 * `jobId` is the session's own counter and is recorded as `"<job>"`. Every
 * write names its `opId`, so an undo can name it and the answers are the
 * same on every run. A name the engine makes up for a copy (a UUIDv7) is
 * recorded as `"<uuid>"`, and a timestamp the clock wrote as `"<now>"`;
 * the Rust runner masks its own answers the same way. So that the mask
 * doesn't hide whether copies got names of their own, each exchange also
 * records how many distinct names it masked (`uuids`).
 *
 * A step may also be one verb of the forms service (`doc.forms.create`,
 * `update`, `updateWidget`, `setSignatureAppearance`, `setButtonImage`,
 * `addWidget`, `copy`), each with the
 * op id it names so an undo can name it. A group whose fixture a
 * conformance suite builds in memory carries it as hex (`fixtureHex`), and
 * a case may open it with a scope and an identity of its own (`open`).
 * Bytes inside a request are recorded as `{ "$hex": ... }`; the runner
 * sends each as a payload the request names `{ "payload": n }`.
 *
 * Each `doc.apply` step also records the events the change publishes
 * (`changeEvents` over its answer): the main thread derives them, so they
 * aren't in the worker's answer, but the Rust `Host` answers them itself.
 */
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import {
  LazyTransport,
  LocalEngine,
  toPageRef,
  type Transport,
  type WorkerRequest,
} from '../../../packages/engine/main/src/index';
import { createInlineTransport } from '../../../packages/engine/main/src/transport/InlineTransport';
import type { Change } from '../../../packages/engine/core/src/mutation/Change';
import {
  API_VERSION,
  BUTTON_IMAGE_AND_LAYOUT_SINCE,
  FIELD_ASSIGNMENT_SINCE,
  FIELD_PLACEHOLDER_SINCE,
  FIELD_PURPOSE_AND_FORMAT_SINCE,
  lacksWhatArrivedIn,
  MARK_IMAGE_OR_NONE_SINCE,
  VALIDATION_INFO_SINCE,
} from '../../../packages/engine/core/src/wire/apiVersion';
import {
  CHANGE_KIND_SINCE,
  changeKindSince,
  changeKindsUnknownTo,
  type ChangeKind,
} from '../../../packages/engine/core/src/wire/changeKinds';
import { CHANGE_KINDS } from '../../../packages/engine/core/src/wire/changeSchemas';
import { changeEvents } from '../../../packages/engine/core/src/events/changeEvents';
import { pdfOf } from '../../../packages/engine/core/src/conformance/pdfOf';
import {
  ANYONE_FIELD_TOKENS,
  ANYONE_FIELDS_PDF,
} from '../../../packages/engine/core/src/conformance/runAnyoneFieldsConformance';
import { FIELD_GROUPS_PDF } from '../../../packages/engine/core/src/conformance/runFieldGroupsConformance';
import { FIELD_LOCKS_PDF } from '../../../packages/engine/core/src/conformance/runFieldLocksConformance';
import {
  IMAGE_FIELD_PDF,
  IMAGE_FIELD_SIGNED_PDF,
  IMAGE_FIELD_TOKENS,
} from '../../../packages/engine/core/src/conformance/runImageFieldConformance';
import { PREDICTION_FIXTURE_PDF } from '../../../packages/engine/core/src/conformance/runAnnotationPredictionConformance';
import { runFormPredictionConformance } from '../../../packages/engine/core/src/conformance/runFormPredictionConformance';
import {
  REPEAT_PAGES_PDF,
  runFormRepeatConformance,
} from '../../../packages/engine/core/src/conformance/runFormRepeatConformance';
import {
  runSigningFlowConformance,
  type SigningFlowConformanceOptions,
} from '../../../packages/engine/core/src/conformance/runSigningFlowConformance';
import type { FormField } from '../../../packages/engine/core/src/forms/field';
import { fieldHoldsValue, fieldValueFactsOf } from '../../../packages/engine/core/src/forms/holdsValue';
import type { ConformanceTestRunner } from '../../../packages/engine/core/src/conformance/runMetadataConformance';
import type { Engine } from '../../../packages/engine/core/src/engine/Engine';
import { isDeepStrictEqual } from 'node:util';
import {
  FIELD_PLACEHOLDER_PDF,
  FIELD_PLACEHOLDER_SIGNED_PDF,
  FIELD_PLACEHOLDER_TOKENS,
} from '../../../packages/engine/core/src/conformance/runFieldPlaceholderConformance';
import {
  PICTURE_BUTTON_PDF,
  PICTURE_BUTTON_TOKENS,
} from '../../../packages/engine/core/src/conformance/runPictureButtonConformance';
import { FIELD_PURPOSE_FORMAT_PDF } from '../../../packages/engine/core/src/conformance/runFieldPurposeFormatConformance';
import { TURNED_FIELDS_PDF } from '../../../packages/engine/core/src/conformance/runWidgetRotationConformance';
import {
  BANDS_JPEG,
  BANDS_PDF,
  BANDS_PNG,
  TWO_PAGE_PDF,
} from '../../../packages/engine/core/src/conformance/stampFixtures';
import type { ChangeResult } from '../../../packages/engine/core/src/mutation/Change';

const packageRoot = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const repoRoot = resolve(packageRoot, '../..');
const vectorsRoot = join(packageRoot, 'vectors', 'changes');

/** Bump when the envelope changes shape. The Rust runner asserts it. */
const SCHEMA_VERSION = 1;

const VIEWPORTS = 'tooling/engine-conformance/fixtures/viewports.pdf';
const ANNOTATIONS = 'tooling/engine-conformance/fixtures/annotation_base.pdf';
const FORMS = 'tooling/engine-conformance/fixtures/form_fields.pdf';

/** A mark a step draws, by name: its bytes are in the group's `fixtures`. */
type Mark =
  | 'png'
  | 'jpeg'
  | 'pdf'
  | 'pdfKeyed'
  | 'pngKeyed'
  | 'twoPage'
  | 'twoPageKeyed'
  | 'markPdfKeyed'
  | 'notAPicture'
  | null;

type Step =
  | { readonly apply: Change; readonly opId: string }
  | { readonly read: 'pages.list' }
  | { readonly read: 'annotations.list'; readonly page: number }
  | { readonly read: 'forms.list' }
  | { readonly call: 'forms.create'; readonly draft: unknown; readonly opId: string }
  | { readonly call: 'forms.update'; readonly field: unknown; readonly patch: unknown; readonly opId: string }
  | {
      /** The first widget of field `widgetOf`, found by a `forms.list` the step records too. */
      readonly call: 'forms.updateWidget';
      readonly widgetOf: string;
      /** Which of its widgets, when not the first. */
      readonly widgetAt?: number;
      /** `'$rect'` for a member stands for the widget's `rect` as the list reads it. */
      readonly patch: Record<string, unknown>;
      readonly opId: string;
    }
  | {
      readonly call: 'forms.setSignatureAppearance';
      readonly field: unknown;
      readonly mark: Mark;
      readonly opId: string;
    }
  | {
      readonly call: 'forms.setButtonImage';
      readonly field: unknown;
      readonly image: Mark;
      readonly opId: string;
    }
  | { readonly call: 'forms.addWidget'; readonly field: unknown; readonly placement: unknown; readonly opId: string }
  | {
      readonly call: 'forms.copy';
      readonly fields: readonly unknown[];
      readonly opId: string;
      /** The widgets to copy, when not every widget of the fields. */
      readonly widgets?: readonly unknown[];
      readonly offset?: { readonly x: number; readonly y: number };
      readonly values?: boolean;
    };

/** The scope and identity a case opens its fixture with; every scope when left out. */
interface Open {
  readonly scope?: readonly string[];
  readonly identity?: Record<string, string>;
}

interface Case {
  readonly name: string;
  readonly covers: string;
  readonly open?: Open;
  readonly steps: readonly Step[];
}

interface Group {
  readonly file: string;
  readonly kind: string;
  /** A fixture's repo path, or a fixture a suite builds in memory, by name. */
  readonly fixture: string | { readonly name: string; readonly bytes: Uint8Array };
  /** Bytes the Rust runner's own checks read, recorded as hex. */
  readonly fixtures?: Record<string, Uint8Array>;
  readonly cases: readonly Case[];
}

const page = (objectNumber: number) => toPageRef(objectNumber);
/** An annotation (or widget) on page 3, the one page of both annotation fixtures. */
const annot = (objectNumber: number) =>
  ({ kind: 'objectNumber', page: page(3), objectNumber }) as const;
const field = (objectNumber: number) => ({ kind: 'objectNumber', objectNumber }) as const;

/** The scale `measurements.test.ts` writes. */
const SCALE = {
  subtype: 'rectilinear',
  ratio: '1 in = 2 m',
  x: [{ unit: 'm', conversion: 0.25, precision: 100 }],
  distance: [{ unit: 'm', conversion: 1, precision: 100 }],
  area: [{ unit: 'm²', conversion: 1, precision: 100 }],
} as const;

const OTHER_SCALE = {
  subtype: 'rectilinear',
  ratio: '1 in = 4 ft',
  x: [{ unit: 'ft', conversion: 0.5, precision: 10 }],
  distance: [{ unit: 'ft', conversion: 1, precision: 10 }],
  area: [{ unit: 'ft²', conversion: 1, precision: 10 }],
} as const;

const apply = (opId: string, change: unknown): Step => ({ apply: change as Change, opId });
const LIST: Step = { read: 'pages.list' };

const GROUPS: readonly Group[] = [
  {
    file: 'viewports.json',
    kind: 'pages.list.viewports',
    fixture: VIEWPORTS,
    cases: [
      {
        name: 'the-layout-carries-each-pages-viewports',
        covers:
          'Page 3 has a foreign viewport then the engine\'s own, in drawing order, the own one marked owned. Page 4 has none and carries no viewports key. Page 5 is turned a quarter: its geospatial viewport comes back in page space, not owned, with the measure the file has.',
        steps: [LIST],
      },
    ],
  },
  {
    file: 'scale.json',
    kind: 'document.apply.pages.setScale',
    fixture: VIEWPORTS,
    cases: [
      {
        name: 'a-scale-on-a-page-without-one',
        covers:
          'Page 4 gets a viewport of its own, over the visible box (its crop box), named EmbedPDF. The result names the page and carries the new layout; so does the read after it.',
        steps: [apply('scale:add', { ops: [{ type: 'pages.setScale', pages: [page(4)], measure: SCALE }] }), LIST],
      },
      {
        name: 'a-scale-replaces-the-engines-own-viewport',
        covers:
          'Page 3 already has one the engine owns: that one becomes the new scale over the visible page, in its place; the foreign one stays as it is.',
        steps: [apply('scale:replace', { ops: [{ type: 'pages.setScale', pages: [page(3)], measure: OTHER_SCALE }] }), LIST],
      },
      {
        name: 'null-removes-the-engines-own-viewport',
        covers: 'A null measure removes every viewport the engine owns on the page and leaves the foreign one.',
        steps: [apply('scale:remove', { ops: [{ type: 'pages.setScale', pages: [page(3)], measure: null }] }), LIST],
      },
      {
        name: 'null-on-a-page-with-none-of-its-own',
        covers: 'Page 5 has only a geospatial viewport, which the engine does not own: removing the scale leaves it.',
        steps: [apply('scale:none', { ops: [{ type: 'pages.setScale', pages: [page(5)], measure: null }] }), LIST],
      },
      {
        name: 'a-scale-on-a-turned-page',
        covers:
          'Page 5 is turned a quarter. Its own viewport covers the visible page in the file, and the layout reads it back in page space, after the geospatial one.',
        steps: [apply('scale:turned', { ops: [{ type: 'pages.setScale', pages: [page(5)], measure: SCALE }] }), LIST],
      },
      {
        name: 'one-change-scales-several-pages',
        covers:
          'Three pages of three sizes in one op: each takes the scale on its own visible box. The result names the first page; the item names them all.',
        steps: [apply('scale:many', { ops: [{ type: 'pages.setScale', pages: [page(3), page(4), page(5)], measure: SCALE }] }), LIST],
      },
      {
        name: 'a-page-named-twice-is-refused',
        covers: 'The same page twice is refused with InvalidArg before anything is written.',
        steps: [apply('scale:twice', { ops: [{ type: 'pages.setScale', pages: [page(4), page(4)], measure: SCALE }] }), LIST],
      },
      {
        name: 'an-unknown-page-is-refused',
        covers: 'An object number no page has refuses the change.',
        steps: [apply('scale:unknown', { ops: [{ type: 'pages.setScale', pages: [page(99)], measure: SCALE }] })],
      },
      {
        name: 'an-undo-puts-back-each-pages-scale',
        covers:
          'Three pages with three different scales before (another one, none, none of its own): the undo puts each back, in steps grouped by what the page had and its box.',
        steps: [
          apply('scale:set', { ops: [{ type: 'pages.setScale', pages: [page(3), page(4), page(5)], measure: SCALE }] }),
          apply('scale:undo', { undoOf: 'scale:set' }),
          LIST,
          apply('scale:redo', { undoOf: 'scale:undo' }),
          LIST,
        ],
      },
      {
        name: 'an-undo-leaves-a-page-whose-scale-moved-on',
        covers:
          'A page given another scale after the change is not the change\'s to undo: the undo skips it and puts back only the other page.',
        steps: [
          apply('scale:first', { ops: [{ type: 'pages.setScale', pages: [page(3), page(4)], measure: SCALE }] }),
          apply('scale:later', { ops: [{ type: 'pages.setScale', pages: [page(4)], measure: OTHER_SCALE }] }),
          apply('scale:undo-first', { undoOf: 'scale:first' }),
          LIST,
        ],
      },
    ],
  },
  {
    file: 'rename.json',
    kind: 'document.apply.annotations.rename',
    fixture: ANNOTATIONS,
    cases: [
      {
        name: 'an-update-renames',
        covers: 'patch.nm writes the annotation\'s own /NM on the same object; its replies still reply to it.',
        steps: [
          apply('rename:new', { ops: [{ type: 'annotations.update', ref: annot(5), patch: { nm: 'renamed-anchor' } }] }),
          { read: 'annotations.list', page: 3 },
        ],
      },
      {
        name: 'null-removes-the-name',
        covers: 'null removes /NM.',
        steps: [
          apply('rename:null', { ops: [{ type: 'annotations.update', ref: annot(5), patch: { nm: null } }] }),
          { read: 'annotations.list', page: 3 },
        ],
      },
      {
        name: 'an-empty-name-removes-it',
        covers: 'An empty name names nothing: it removes /NM, as a create given one writes none.',
        steps: [apply('rename:empty', { ops: [{ type: 'annotations.update', ref: annot(7), patch: { nm: '' } }] })],
      },
      {
        name: 'a-name-another-annotation-has-is-refused',
        covers: 'A new name must be free on the page (ISO 32000-2 §12.5.2): InvalidArg.',
        steps: [apply('rename:taken', { ops: [{ type: 'annotations.update', ref: annot(5), patch: { nm: 'a-reply' } }] })],
      },
      {
        name: 'the-name-it-has-is-no-change',
        covers: 'A name sent back as it reads is not a new name, and passes.',
        steps: [apply('rename:same', { ops: [{ type: 'annotations.update', ref: annot(5), patch: { nm: 'the-anchor' } }] })],
      },
      {
        name: 'a-name-an-earlier-op-freed',
        covers:
          'Checked against the page as the change\'s earlier ops left it: the first op frees the-anchor, and the second takes it.',
        steps: [
          apply('rename:swap', {
            ops: [
              { type: 'annotations.update', ref: annot(5), patch: { nm: 'was-the-anchor' } },
              { type: 'annotations.update', ref: annot(7), patch: { nm: 'the-anchor' } },
            ],
          }),
          { read: 'annotations.list', page: 3 },
        ],
      },
      {
        name: 'an-undo-puts-the-name-back',
        covers: 'The undo of a rename gives the annotation the name it had.',
        steps: [
          apply('rename:do', { ops: [{ type: 'annotations.update', ref: annot(5), patch: { nm: 'renamed-anchor' } }] }),
          apply('rename:undo', { undoOf: 'rename:do' }),
          { read: 'annotations.list', page: 3 },
        ],
      },
    ],
  },
  {
    file: 'annotation-copy.json',
    kind: 'document.apply.annotations.copy',
    fixture: ANNOTATIONS,
    cases: [
      {
        name: 'copy-one',
        covers:
          'One annotation copied onto its own page, where it was: a new object with the source\'s data, a name of its own, no links. The refMap maps the source to its copy.',
        steps: [
          apply('copy:one', { ops: [{ type: 'annotations.copy', refs: [annot(5)] }] }),
          { read: 'annotations.list', page: 3 },
        ],
      },
      {
        name: 'copy-moved-by-an-offset',
        covers: 'The offset is in page points from the top-left: x to the right, y down.',
        steps: [apply('copy:offset', { ops: [{ type: 'annotations.copy', refs: [annot(5)], offset: { x: 30, y: 40 } }] })],
      },
      {
        name: 'a-reply-copied-with-its-parent-replies-to-its-copy',
        covers:
          'The anchor and two replies (one a reply, one a group member): the copies form a group of their own, each reply replying to the anchor\'s copy with the same type.',
        steps: [
          apply('copy:group', { ops: [{ type: 'annotations.copy', refs: [annot(5), annot(7), annot(8)] }] }),
          { read: 'annotations.list', page: 3 },
        ],
      },
      {
        name: 'a-reply-copied-alone-stands-alone',
        covers: 'A reply whose parent is not copied loses its link.',
        steps: [apply('copy:alone', { ops: [{ type: 'annotations.copy', refs: [annot(7)] }] })],
      },
      {
        name: 'an-unsupported-kind-is-dropped',
        covers: 'A kind the engine does not model is left out, and dropped names it; the rest is copied.',
        steps: [apply('copy:drop', { ops: [{ type: 'annotations.copy', refs: [annot(10), annot(9)] }] })],
      },
      {
        name: 'a-reversed-rect-refuses-the-copy',
        covers:
          'Annotation 6 has its /Rect corners the other way round and reads with a negative width, which its create schema refuses: the whole change is refused with InvalidArg before the first write.',
        steps: [apply('copy:reversed', { ops: [{ type: 'annotations.copy', refs: [annot(9), annot(6)] }] })],
      },
      {
        name: 'one-named-twice-is-copied-twice',
        covers: 'Named twice, copied twice; the refMap has it twice.',
        steps: [apply('copy:twice', { ops: [{ type: 'annotations.copy', refs: [annot(9), annot(9)] }] })],
      },
      {
        name: 'the-copies-take-the-numbers-given',
        covers: 'objectNumbers names each copy, in the order of the refs.',
        steps: [apply('copy:numbers', { ops: [{ type: 'annotations.copy', refs: [annot(5), annot(9)], objectNumbers: [40, 41] }] })],
      },
      {
        name: 'copies-on-another-page',
        covers:
          'With page, the copies go on that page (a blank page the same change inserts at object 60), the same spot from its top-left, moved by the offset; a reply copied with its parent still replies to its copy there.',
        steps: [
          apply('copy:page', {
            ops: [
              { type: 'pages.insertBlank', spec: { size: { width: 300, height: 400 } }, objectNumbers: [60] },
              { type: 'annotations.copy', refs: [annot(5), annot(7)], page: page(60), offset: { x: 10, y: 10 } },
            ],
          }),
          { read: 'annotations.list', page: 60 },
        ],
      },
      {
        name: 'a-page-the-document-lacks-is-refused',
        covers: 'A page no page has refuses the copy before anything is read.',
        steps: [apply('copy:nopage', { ops: [{ type: 'annotations.copy', refs: [annot(5)], page: page(99) }] })],
      },
      {
        name: 'an-unknown-annotation-is-refused',
        covers: 'A ref no annotation has refuses the change.',
        steps: [apply('copy:unknown', { ops: [{ type: 'annotations.copy', refs: [annot(99)] }] })],
      },
      {
        name: 'an-undo-takes-the-copies-away',
        covers: 'The undo deletes the copies; the page reads as it did.',
        steps: [
          apply('copy:do', { ops: [{ type: 'annotations.copy', refs: [annot(5), annot(7)] }] }),
          apply('copy:undo', { undoOf: 'copy:do' }),
          { read: 'annotations.list', page: 3 },
        ],
      },
    ],
  },
  {
    file: 'form-copy.json',
    kind: 'document.apply.forms.copy',
    fixture: FORMS,
    cases: [
      {
        name: 'copy-a-text-field',
        covers:
          'A text field copied: a new field under a free name, with its widget on the same page, and its source\'s value.',
        steps: [apply('fcopy:text', { ops: [{ type: 'forms.copy', fields: [field(4)] }] }), { read: 'forms.list' }],
      },
      {
        name: 'copy-without-values',
        covers: 'values: false leaves the copy at its default value.',
        steps: [apply('fcopy:novalue', { ops: [{ type: 'forms.copy', fields: [field(4)], values: false }] })],
      },
      {
        name: 'copy-a-radio-group',
        covers: 'A radio group copies with both its widgets, moved by the offset.',
        steps: [
          apply('fcopy:radio', { ops: [{ type: 'forms.copy', fields: [field(9)], offset: { x: 0, y: 100 } }] }),
          { read: 'forms.list' },
        ],
      },
      {
        name: 'copy-one-widget-of-a-group',
        covers: 'widgets names the widgets to copy when not every one; without values the copy has its default.',
        steps: [apply('fcopy:widget', { ops: [{ type: 'forms.copy', fields: [field(9)], widgets: [annot(7)], values: false }] })],
      },
      {
        name: 'a-value-on-a-widget-left-out-is-refused',
        covers:
          'The group is on Blue, the export value of widget 8; copying only widget 7 with its value names a value no copied widget has, and the change is refused with InvalidArg.',
        steps: [apply('fcopy:widget-value', { ops: [{ type: 'forms.copy', fields: [field(9)], widgets: [annot(7)] }] })],
      },
      {
        name: 'the-copies-take-the-numbers-given',
        covers: 'objectNumbers: for each field, its own number, then one for each widget copied.',
        steps: [apply('fcopy:numbers', { ops: [{ type: 'forms.copy', fields: [field(9)], objectNumbers: [50, 51, 52] }] })],
      },
      {
        name: 'copies-on-another-page',
        covers:
          'With page, every copied widget goes on that page (a blank page the same change inserts at object 60), the same spot from its top-left.',
        steps: [
          apply('fcopy:page', {
            ops: [
              { type: 'pages.insertBlank', spec: { size: { width: 300, height: 400 } }, objectNumbers: [60] },
              { type: 'forms.copy', fields: [field(9)], page: page(60) },
            ],
          }),
          { read: 'forms.list' },
        ],
      },
      {
        name: 'an-unknown-field-is-refused',
        covers: 'A field ref no field has refuses the change.',
        steps: [apply('fcopy:unknown', { ops: [{ type: 'forms.copy', fields: [field(9999)] }] })],
      },
      {
        name: 'an-undo-takes-the-copies-away',
        covers: 'The undo deletes the copied fields and their widgets; the form reads as it did.',
        steps: [
          apply('fcopy:do', { ops: [{ type: 'forms.copy', fields: [field(4), field(9)] }] }),
          apply('fcopy:undo', { undoOf: 'fcopy:do' }),
          { read: 'forms.list' },
        ],
      },
    ],
  },
  {
    file: 'widget-rename.json',
    kind: 'document.apply.forms.updateWidget.rename',
    fixture: FORMS,
    cases: [
      {
        name: 'a-widget-update-renames',
        covers: 'patch.nm on forms.updateWidget writes the widget\'s own /NM, as an annotation update does.',
        steps: [
          apply('wrename:new', { ops: [{ type: 'forms.updateWidget', widget: annot(7), patch: { nm: 'red-widget' } }] }),
          { read: 'annotations.list', page: 3 },
        ],
      },
      {
        name: 'null-removes-the-widgets-name',
        covers: 'null removes /NM.',
        steps: [apply('wrename:null', { ops: [{ type: 'forms.updateWidget', widget: annot(7), patch: { nm: null } }] })],
      },
      {
        name: 'a-name-another-annotation-has-is-refused',
        covers:
          'A new name must be free on the page, as the change\'s earlier ops left it: the first op names widget 7 shared, so the second is refused with InvalidArg.',
        steps: [
          apply('wrename:taken', {
            ops: [
              { type: 'forms.updateWidget', widget: annot(7), patch: { nm: 'shared' } },
              { type: 'forms.updateWidget', widget: annot(8), patch: { nm: 'shared' } },
            ],
          }),
        ],
      },
    ],
  },
];

// --- Recording at the worker boundary ---------------------------------------

/** Every name a copy makes up is a UUIDv7. */
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;

/**
 * A write stamps `modifiedAt` (and a copy its dates) from the clock. Every
 * date the fixtures carry is from 2024, so a timestamp after 2025 is the
 * clock's, and is recorded as `"<now>"`.
 */
const TIMESTAMP = /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d+)?(Z|[+-]\d{2}:\d{2})$/;
const CLOCK_AFTER = Date.parse('2025-01-01T00:00:00Z');

/** The distinct names `plain` masked since the last `takeUuids()`. */
let maskedUuids = new Set<string>();
function takeUuids(): number {
  const count = maskedUuids.size;
  maskedUuids = new Set();
  return count;
}

const hex = (bytes: Uint8Array) => Buffer.from(bytes).toString('hex');

function plain(value: unknown): unknown {
  if (value instanceof ArrayBuffer) return { $hex: hex(new Uint8Array(value)) };
  if (ArrayBuffer.isView(value)) {
    return { $hex: hex(new Uint8Array(value.buffer, value.byteOffset, value.byteLength)) };
  }
  if (Array.isArray(value)) return value.map(plain);
  if (typeof value === 'string' && UUID.test(value)) {
    maskedUuids.add(value);
    return '<uuid>';
  }
  if (typeof value === 'string' && TIMESTAMP.test(value) && Date.parse(value) >= CLOCK_AFTER)
    return '<now>';
  if (value === null || typeof value !== 'object') return value;
  return Object.fromEntries(
    Object.entries(value)
      .filter(([, entry]) => entry !== undefined)
      .map(([key, entry]) => {
        if (key === 'jobId') return [key, '<job>'];
        if (key === 'docId') return [key, '<doc>'];
        return [key, plain(entry)];
      }),
  );
}

interface Exchange {
  request: unknown;
  answer?: unknown;
  /** How many distinct names the answer's `<uuid>` masks stand for. */
  uuids?: number;
}

/** The `docId` each recorded request named, before {@link plain} masked it. */
const docIdOf = new WeakMap<Exchange, unknown>();

function recordingEngine(): { engine: LocalEngine; take: () => Exchange[] } {
  let exchanges: Exchange[] = [];
  const byJob = new Map<unknown, Exchange>();
  const inner = new LazyTransport(() =>
    createInlineTransport({
      prefer: 'wasm',
      wasm: {
        print: (message: string) => process.stderr.write(`${message}\n`),
        printErr: (message: string) => process.stderr.write(`${message}\n`),
      },
    }),
  );
  const transport: Transport = {
    send(pack) {
      const request = pack.payload as WorkerRequest & { jobId?: unknown };
      const exchange: Exchange = { request: plain(request) };
      docIdOf.set(exchange, (request as { docId?: unknown }).docId);
      takeUuids();
      exchanges.push(exchange);
      byJob.set(request.jobId, exchange);
      inner.send(pack);
    },
    start: () => inner.start(),
    onMessage: (handler) =>
      inner.onMessage((message) => {
        const response = ((message as { payload?: unknown }).payload ?? message) as {
          kind: string;
          jobId: unknown;
          result?: unknown;
          error?: { code?: unknown };
        };
        const exchange = byJob.get(response.jobId);
        if (exchange && exchange.answer === undefined) {
          exchange.answer =
            response.kind === 'resolve'
              ? { resolve: plain(response.result) }
              : { reject: String(response.error?.code) };
          exchange.uuids = takeUuids();
        }
        handler(message);
      }),
    terminate: () => inner.terminate(),
  };
  return {
    engine: LocalEngine.fromTransport({ transport }),
    take: () => {
      const taken = exchanges;
      exchanges = [];
      return taken;
    },
  };
}

async function runCase(group: Group, entry: Case): Promise<unknown> {
  const bytes =
    typeof group.fixture === 'string'
      ? new Uint8Array(await readFile(join(repoRoot, group.fixture)))
      : group.fixture.bytes.slice();
  const { engine, take } = recordingEngine();
  try {
    const doc = await engine.open(
      { kind: 'bytes', id: `changes:${entry.name}`, bytes },
      {
        scope: [...(entry.open?.scope ?? ['*'])],
        ...(entry.open?.identity ? { identity: entry.open.identity } : {}),
      },
    );
    take();
    const steps: unknown[] = [];
    try {
      for (const step of entry.steps) {
        let events: unknown;
        try {
          if ('apply' in step) {
            const result = await doc.apply(step.apply, { opId: step.opId });
            events = plain(changeEvents(result as unknown as ChangeResult));
            takeUuids();
          } else if ('call' in step) {
            await callStep(doc, group, step);
          } else if (step.read === 'pages.list') await doc.pages.list();
          else if (step.read === 'annotations.list')
            await doc.page(toPageRef(step.page)).annotations.list();
          else await doc.forms.list();
        } catch (error) {
          if ((error as { code?: unknown })?.code === undefined) throw error;
        }
        steps.push({ ...step, exchanges: take(), ...(events === undefined ? {} : { events }) });
      }
    } finally {
      await doc.close();
    }
    return { name: entry.name, covers: entry.covers, steps };
  } finally {
    await engine.destroy();
  }
}

/** The mark a step names, as its caller passes it. */
function markOf(group: Group, mark: Mark): unknown {
  if (mark === null) return null;
  const bytes = (name: string) => group.fixtures![name]!.slice();
  switch (mark) {
    case 'png':
      return bytes('png');
    case 'jpeg':
      return bytes('jpeg');
    case 'pdf':
      return bytes('pdf');
    case 'pdfKeyed':
      return { pdf: bytes('pdf') };
    case 'pngKeyed':
      return { pdf: bytes('png') };
    case 'twoPage':
      return bytes('twoPage');
    case 'twoPageKeyed':
      return { pdf: bytes('twoPage') };
    case 'markPdfKeyed':
      return { pdf: bytes('markPdf') };
    case 'notAPicture':
      return new TextEncoder().encode('no picture at all');
  }
}

type Called = Extract<Step, { readonly call: string }>;

/** One verb of the forms service, with the op id the step names. */
async function callStep(doc: Awaited<ReturnType<LocalEngine['open']>>, group: Group, step: Called) {
  const forms = doc.forms as unknown as Record<string, (...args: unknown[]) => Promise<unknown>>;
  const options = { opId: step.opId };
  switch (step.call) {
    case 'forms.create':
      return forms.create!(step.draft, options);
    case 'forms.update':
      return forms.update!(step.field, step.patch, options);
    case 'forms.updateWidget': {
      const { fields, widgets } = await doc.forms.list();
      const ref = fields.find((f) => f.name === step.widgetOf)!.widgets[step.widgetAt ?? 0]!.ref!;
      const row = widgets.find((w) => JSON.stringify(w.ref) === JSON.stringify(ref))!;
      const patch = Object.fromEntries(
        Object.entries(step.patch).map(([key, value]) => [key, value === '$rect' ? row.rect : value]),
      );
      return forms.updateWidget!(ref, patch, options);
    }
    case 'forms.setSignatureAppearance':
      return forms.setSignatureAppearance!(step.field, markOf(group, step.mark), options);
    case 'forms.setButtonImage':
      return forms.setButtonImage!(step.field, markOf(group, step.image), options);
    case 'forms.addWidget':
      return forms.addWidget!(step.field, step.placement, options);
    case 'forms.copy':
      return forms.copy!(step.fields, {
        ...options,
        ...(step.offset ? { offset: step.offset } : {}),
        ...(step.values === undefined ? {} : { values: step.values }),
        ...(step.widgets === undefined ? {} : { widgets: step.widgets }),
      });
  }
}

// --- Cases of the 2026-11-27 catch-up ----------------------------------------

const fqn = (name: string) => ({ kind: 'fqn', name }) as const;
const create = (opId: string, draft: unknown): Step => ({ call: 'forms.create', draft, opId });
const update = (opId: string, name: string, patch: unknown): Step => ({
  call: 'forms.update',
  field: fqn(name),
  patch,
  opId,
});
const applyUpdate = (opId: string, name: string, patch: unknown, expect?: unknown): Step =>
  apply(opId, {
    ops: [{ type: 'forms.update', field: fqn(name), patch, ...(expect ? { expect } : {}) }],
  });
const undo = (opId: string, of: string): Step => apply(opId, { undoOf: of });
const FORMS_LIST: Step = { read: 'forms.list' };

/** `FIELD_PURPOSE_FORMAT_TOKENS`. */
const PF = {
  designer: { scope: ['doc.open', 'doc.render', 'doc.download', 'doc.forms.modify'] },
  filler: { scope: ['doc.open', 'doc.render', 'doc.forms.fill'] },
  reader: { scope: ['doc.open', 'doc.render', 'doc.forms.read'] },
} as const satisfies Record<string, Open>;

const DATE_FORMAT = 'AFDate_FormatEx("m/d/yy");';
const pfRect = (row: number) => ({ x: 40, y: 40 + row * 30, width: 200, height: 24 });
const placed = (row: number) => [{ page: toPageRef(3), rect: pfRect(row) }];

const PURPOSES_REFUSED: readonly unknown[] = [
  '',
  ' email',
  'email ',
  '\tname',
  'p'.repeat(257),
  'billing\u0000account',
  7,
  {},
];

const FORMATS_REFUSED: readonly unknown[] = [
  { kind: 'other' },
  { kind: 'number', pattern: '0.00' },
  { kind: 'date' },
  { kind: 'date', pattern: '' },
  { kind: 'date', pattern: 'm/d/yy");app.alert("x' },
  { kind: 'date', pattern: 'm\\d' },
  { kind: 'date', pattern: "d 'of' mmmm" },
  { kind: 'date', pattern: 'dddd, mmmm d' },
  { kind: 'date', pattern: 'yyy' },
  { kind: 'date', pattern: 'd/m/y' },
  { kind: 'date', pattern: 'yyyymmdd' },
  { kind: 'time', pattern: 'HH.MM' },
  { kind: 'time', pattern: 'H:M' },
  { kind: 'date', pattern: 'dd:mm:yyyy' },
  { kind: 'date', pattern: '/ - .' },
  { kind: 'date', pattern: `dd${' '.repeat(59)}yyyy` },
  { kind: 'date', pattern: 'yyyy/mm/mm/dd' },
  { kind: 'date', pattern: 'mmm mm d' },
  { kind: 'time', pattern: 'HH:MM s' },
  { kind: 'date', pattern: 'HH:MM' },
  { kind: 'date', pattern: 'h:MM:ss tt' },
  { kind: 'time', pattern: 'dd/mm/yyyy' },
  { kind: 'time', pattern: 'yyyy' },
  { kind: 'time', pattern: 'm/d/yy HH:MM' },
  'dd/mm/yyyy',
];

const SCRIPT = { type: 'javascript', script: 'event.rc = true;' } as const;
const DATE = { kind: 'date', pattern: 'dd/mm/yyyy' } as const;

const PURPOSE_FORMAT_CASES: readonly Case[] = [
  {
    name: 'a-format-and-a-purpose-read-as-acrobat-decides',
    covers:
      "Each field's format from its format script alone, Acrobat's date and time calls in every wording, other scripts as other, a keystroke script alone as none; a purpose from /EMBD_Metadata /Purpose, one with space around it as none; list and signature fields carry no format.",
    open: PF.reader,
    steps: [FORMS_LIST],
  },
  {
    name: 'a-create-names-a-purpose-on-every-kind',
    covers: 'A text field, a checkbox, a signature field and a push button each take a purpose; left out or null, none.',
    open: PF.designer,
    steps: [
      create('pf:c1', { kind: 'text', name: 'made_email', purpose: 'email', widgets: placed(0) }),
      create('pf:c2', { kind: 'checkbox', name: 'made_consent', purpose: 'acme:consent', widgets: placed(1) }),
      create('pf:c3', { kind: 'signature', name: 'made_signature', purpose: 'signature', widgets: placed(2) }),
      create('pf:c4', { kind: 'pushbutton', name: 'made_button', purpose: 'initials', widgets: placed(3) }),
      create('pf:c5', { kind: 'text', name: 'made_plain', widgets: placed(4) }),
      create('pf:c6', { kind: 'text', name: 'made_none', purpose: null, widgets: placed(5) }),
      FORMS_LIST,
    ],
  },
  {
    name: 'an-update-sets-keeps-and-removes-a-purpose',
    covers:
      'A purpose is form design alone, on a field in a group the designer may not assign; left out it stays; null takes it away; none to take away is no change; a signature field has one like any other.',
    open: PF.designer,
    steps: [
      update('pf:u1', 'full_name', { purpose: 'organization' }),
      update('pf:u2', 'full_name', { required: true }),
      update('pf:u3', 'full_name', { purpose: null }),
      update('pf:u4', 'plain_one', { purpose: null }),
      update('pf:u5', 'sign_here', { purpose: 'initials' }),
    ],
  },
  {
    name: 'a-purpose-that-is-none-is-refused',
    covers:
      'An empty purpose, one with space at either end, one past 256 characters, one with a NUL, a number and an object are refused by an update and a create with InvalidArg; the longest is taken, and any other character is kept.',
    open: PF.designer,
    steps: [
      ...PURPOSES_REFUSED.flatMap((purpose, at) => [
        update(`pf:np${at}`, 'full_name', { purpose }),
        create(`pf:nc${at}`, { kind: 'text', name: 'never_made', purpose }),
      ]),
      update('pf:long', 'full_name', { purpose: 'p'.repeat(256) }),
      ...['two\nlines', 'caf\u00e9', '\u65e5\u4ed8', 'a(b)\\c', 'a\u0001b'].map((purpose, at) =>
        update(`pf:kept${at}`, 'full_name', { purpose }),
      ),
      FORMS_LIST,
    ],
  },
  {
    name: 'undo-puts-a-purpose-back',
    covers: 'Undo puts a purpose back and its undo sets it again; after a later change the undo puts it back by value.',
    open: PF.designer,
    steps: [
      applyUpdate('pf:set', 'full_name', { purpose: 'email' }),
      undo('pf:undo', 'pf:set'),
      undo('pf:redo', 'pf:undo'),
      applyUpdate('pf:removed', 'sign_here', { purpose: null }),
      applyUpdate('pf:later', 'sign_here', { required: true }),
      undo('pf:undo2', 'pf:removed'),
      FORMS_LIST,
    ],
  },
  {
    name: 'an-update-that-expects-a-purpose',
    covers: 'expect: { purpose } holds the update to a field that has it: null on full_name is a ChangeConflict, its own purpose applies.',
    open: PF.designer,
    steps: [
      applyUpdate('pf:e1', 'full_name', { purpose: 'email' }, { purpose: null }),
      applyUpdate('pf:e2', 'full_name', { purpose: 'email' }, { purpose: 'name' }),
    ],
  },
  {
    name: 'a-create-writes-a-date-and-a-time-as-acrobat-does',
    covers:
      "A text field's date, a text field's time (the keystroke script names the standard time pattern by number) and a dropdown's date are written as the two scripts Acrobat writes, with form design alone; left out or null, none.",
    open: PF.designer,
    steps: [
      create('pf:d1', { kind: 'text', name: 'made_date', format: { kind: 'date', pattern: 'dd/mm/yyyy' }, widgets: placed(0) }),
      create('pf:d2', { kind: 'text', name: 'made_time', format: { kind: 'time', pattern: 'h:MM tt' }, widgets: placed(1) }),
      create('pf:d3', {
        kind: 'combobox',
        name: 'made_dropdown',
        edit: true,
        format: { kind: 'date', pattern: 'mmm d, yyyy' },
        widgets: placed(2),
      }),
      create('pf:d4', { kind: 'text', name: 'made_plain', widgets: placed(3) }),
      create('pf:d5', { kind: 'text', name: 'made_none', format: null, widgets: placed(4) }),
    ],
  },
  {
    name: 'an-update-sets-replaces-and-removes-a-format',
    covers: 'A format is set, kept when left out, replaced by a time, removed by null with both scripts; a dropdown takes one.',
    open: PF.designer,
    steps: [
      update('pf:f1', 'plain_six', { format: { kind: 'date', pattern: 'yyyy-mm-dd' } }),
      update('pf:f2', 'plain_six', { required: true }),
      update('pf:f3', 'plain_six', { format: { kind: 'time', pattern: 'HH:MM:ss' } }),
      update('pf:f4', 'plain_six', { format: null }),
      update('pf:f5', 'dropdown_date', { format: { kind: 'date', pattern: 'd-mmm-yy' } }),
    ],
  },
  {
    name: 'a-format-owns-the-two-scripts',
    covers:
      "null removes another format with its keystroke script; with no format, a keystroke script alone stays; a format replaces a keystroke script it didn't write.",
    open: PF.designer,
    steps: [
      update('pf:o1', 'plain_five', { format: null }),
      update('pf:o2', 'plain_three', { format: null }),
      update('pf:o3', 'own_keystroke', { format: { kind: 'time', pattern: 'HH:MM' } }),
    ],
  },
  {
    name: 'the-format-a-field-has-changes-nothing',
    covers:
      "The format a field already has, in Acrobat's older numbered wording, changes nothing; an other format and a date with its own keystroke script stay through a write of something else.",
    open: PF.designer,
    steps: [
      update('pf:s1', 'plain_four', { format: { kind: 'date', pattern: 'm/d' } }),
      update('pf:s2', 'plain_five', { required: true }),
      update('pf:s3', 'own_keystroke', { alternateName: 'A date' }),
    ],
  },
  {
    name: 'a-format-that-is-none-is-refused',
    covers:
      'Another kind, a pattern of no kind, one whose writing does not read back, one with a part twice, one of the other kind and a bare string are refused by an update and a create with InvalidArg before anything is written; the longest pattern is taken; a date may carry a time.',
    steps: [
      ...FORMATS_REFUSED.flatMap((format, at) => [
        update(`pf:nf${at}`, 'plain_one', { format }),
        create(`pf:nfc${at}`, { kind: 'text', name: 'never_made', format }),
      ]),
      update('pf:longest', 'plain_one', { format: { kind: 'date', pattern: `dd${' '.repeat(58)}yyyy` } }),
      update('pf:withtime', 'plain_one', { format: { kind: 'date', pattern: 'dd/mm/yyyy HH:MM' } }),
      FORMS_LIST,
    ],
  },
  {
    name: 'a-format-goes-on-a-text-field-and-a-dropdown-only',
    covers:
      'A list and a signature field refuse a format and null; a checkbox create refuses one; a format beside actions.format, actions.keystroke or a null keystroke is refused; beside a validate script it goes.',
    steps: [
      ...['list_with_script', 'sign_here'].flatMap((name, at) => [
        update(`pf:fam${at}`, name, { format: DATE }),
        update(`pf:famnull${at}`, name, { format: null }),
      ]),
      create('pf:famcheck', { kind: 'checkbox', name: 'never_made', format: DATE }),
      ...[{ format: SCRIPT }, { keystroke: SCRIPT }, { keystroke: null }].flatMap((actions, at) => [
        update(`pf:beside${at}`, 'plain_six', { format: DATE, actions }),
        create(`pf:besidec${at}`, { kind: 'text', name: 'never_made', format: DATE, actions }),
      ]),
      update('pf:both', 'plain_six', { format: DATE, actions: { validate: SCRIPT } }),
    ],
  },
  {
    name: 'a-script-write-changes-the-format',
    covers: "A format read back is the scripts': a date script makes a date, other code makes other, removing it makes none.",
    steps: [
      update('pf:w1', 'plain_six', { actions: { format: { type: 'javascript', script: 'AFDate_FormatEx("d/m/yy")' } } }),
      update('pf:w2', 'plain_six', { actions: { format: { type: 'javascript', script: 'event.value = "x";' } } }),
      update('pf:w3', 'plain_six', { actions: { format: null } }),
    ],
  },
  {
    name: 'undo-puts-a-format-back',
    covers:
      'Undo puts back the older wording a format replaced, and its undo sets the format again; a removed number format comes back whole; after a later change the undo puts a set format back by value.',
    open: PF.designer,
    steps: [
      applyUpdate('pf:uf1', 'plain_four', { format: { kind: 'time', pattern: 'HH:MM' } }),
      undo('pf:uf1u', 'pf:uf1'),
      undo('pf:uf1r', 'pf:uf1u'),
      applyUpdate('pf:uf2', 'plain_five', { format: null }),
      undo('pf:uf2u', 'pf:uf2'),
      applyUpdate('pf:uf3', 'plain_six', { format: DATE }),
      applyUpdate('pf:uf3l', 'plain_six', { required: true }),
      undo('pf:uf3u', 'pf:uf3'),
      FORMS_LIST,
    ],
  },
  {
    name: 'after-a-later-change-the-undo-of-a-format-puts-back-what-it-replaced',
    covers: 'A number format and an older wording a format replaced come back as written after a later change to the field.',
    open: PF.designer,
    steps: [
      applyUpdate('pf:l1', 'plain_five', { format: DATE }),
      applyUpdate('pf:l1l', 'plain_five', { required: true }),
      undo('pf:l1u', 'pf:l1'),
      applyUpdate('pf:l2', 'plain_four', { format: { kind: 'time', pattern: 'HH:MM' } }),
      applyUpdate('pf:l2l', 'plain_four', { required: true }),
      undo('pf:l2u', 'pf:l2'),
      FORMS_LIST,
    ],
  },
  {
    name: 'the-undo-of-a-format-leaves-a-script-written-since',
    covers: 'A keystroke script written after a format is someone else\'s work: the undo is skipped and both scripts stay.',
    steps: [
      applyUpdate('pf:k1', 'plain_six', { format: DATE }),
      applyUpdate('pf:k2', 'plain_six', {
        actions: { keystroke: { type: 'javascript', script: 'event.rc = /^[0-9/]*$/.test(event.value);' } },
      }),
      undo('pf:k1u', 'pf:k1'),
      FORMS_LIST,
    ],
  },
  {
    name: 'the-undo-of-a-format-over-a-goto-puts-all-back',
    covers: 'With nothing changed since, the undo of a format over a script that goes on to a GoTo puts the script and the GoTo back.',
    open: PF.designer,
    steps: [applyUpdate('pf:g1', 'goes_on', { format: DATE }), undo('pf:g1u', 'pf:g1'), FORMS_LIST],
  },
  {
    name: 'the-undo-of-a-format-over-a-goto-after-a-change-puts-nothing-back',
    covers: "After a later change the GoTo can't go back by value, so neither script is touched and the undo is skipped.",
    open: PF.designer,
    steps: [
      applyUpdate('pf:g2', 'goes_on', { format: DATE }),
      applyUpdate('pf:g2l', 'goes_on', { required: true }),
      undo('pf:g2u', 'pf:g2'),
      FORMS_LIST,
    ],
  },
  {
    name: 'the-undo-of-a-script-over-a-goto-after-a-change-puts-nothing-back',
    covers: 'A script written over such actions follows the same rule.',
    steps: [
      applyUpdate('pf:g3', 'goes_on', { actions: { format: { type: 'javascript', script: 'event.value = event.value.trim();' } } }),
      applyUpdate('pf:g3l', 'goes_on', { required: true }),
      undo('pf:g3u', 'pf:g3'),
    ],
  },
  {
    name: 'an-update-that-expects-a-format',
    covers: 'expect: { format } holds the update to a field that has it: null on plain_one is a ChangeConflict, its own date applies.',
    open: PF.designer,
    steps: [
      applyUpdate('pf:x1', 'plain_one', { format: { kind: 'time', pattern: 'HH:MM' } }, { format: null }),
      applyUpdate('pf:x2', 'plain_one', { format: { kind: 'time', pattern: 'HH:MM' } }, { format: { kind: 'date', pattern: 'm/d/yy' } }),
    ],
  },
  {
    name: 'a-copy-keeps-a-purpose-and-a-format-without-the-script-right',
    covers:
      'Without doc.forms.script a copy keeps a purpose and a date or time format, written from the pattern, and reports nothing dropped.',
    open: PF.designer,
    steps: [
      update('pf:cp0', 'plain_one', { purpose: 'date-signed' }),
      { call: 'forms.copy', fields: ['plain_one', 'time_numbered', 'dropdown_date', 'sign_here'].map(fqn), opId: 'pf:cp1' },
    ],
  },
  {
    name: 'a-copy-without-the-script-right-leaves-out-what-is-no-date-or-time',
    covers: "An other format is left out and reported; a date's own keystroke script of other code is reported and the copy gets the format's own.",
    open: PF.designer,
    steps: [{ call: 'forms.copy', fields: ['plain_five', 'own_keystroke'].map(fqn), opId: 'pf:cp2' }],
  },
  {
    name: 'a-copy-with-the-script-right-keeps-the-scripts-as-written',
    covers: 'With doc.forms.script a copy keeps the older wording and a keystroke script of its own as they are.',
    steps: [{ call: 'forms.copy', fields: ['plain_four', 'own_keystroke'].map(fqn), opId: 'pf:cp3' }],
  },
  {
    name: 'both-take-form-design',
    covers:
      'A filler is refused a purpose and a format by an update and a create (Forbidden, doc.forms.modify) and reads both; a designer is refused the same format as a script of her own (doc.forms.script) and may set the format and a purpose.',
    open: PF.filler,
    steps: [
      update('pf:r1', 'plain_six', { purpose: 'email' }),
      update('pf:r2', 'plain_six', { format: { kind: 'date', pattern: 'm/d/yy' } }),
      update('pf:r3', 'plain_one', { format: null }),
      create('pf:r4', { kind: 'text', name: 'never_made', purpose: 'email' }),
      create('pf:r5', { kind: 'text', name: 'never_made', format: { kind: 'date', pattern: 'm/d/yy' } }),
      FORMS_LIST,
    ],
  },
  {
    name: 'a-designer-writes-a-format-not-its-script',
    covers: 'The same format as a script takes doc.forms.script, which a designer lacks; as a format, with a purpose, it is form design.',
    open: PF.designer,
    steps: [
      update('pf:r6', 'plain_six', { actions: { format: { type: 'javascript', script: DATE_FORMAT } } }),
      update('pf:r7', 'plain_six', { format: { kind: 'date', pattern: 'm/d/yy' }, purpose: 'date-signed' }),
    ],
  },
];

/** `FIELD_GROUP_TOKENS`. */
const FG = {
  seller: { scope: ['doc.open', 'doc.render', 'fields:*:group=seller'], identity: {} },
  buyer: {
    scope: ['doc.open', 'doc.render', 'fields:fill:group=buyer', 'fields:sign:group=buyer'],
    identity: { userId: 'alice', displayName: 'Alice' },
  },
  designer: {
    scope: ['doc.open', 'doc.render', 'doc.forms.modify', 'fields:set-group:group=buyer'],
    identity: { userId: 'lisa', groupId: 'legal' },
  },
} as const satisfies Record<string, Open>;

const fgPlaced = (x: number) => [{ page: toPageRef(3), rect: { x, y: 200, width: 100, height: 20 } }];

const FIELD_GROUP_CASES: readonly Case[] = [
  {
    name: 'a-new-field-is-in-no-group-unless-its-draft-names-one',
    covers: "A designer whose own group is legal makes a field in no group, left out, null, or as one op of a change.",
    open: FG.designer,
    steps: [
      create('fg:c1', { kind: 'text', name: 'clause', widgets: fgPlaced(20) }),
      create('fg:c2', { kind: 'text', name: 'note', groupId: null, widgets: fgPlaced(140) }),
      apply('fg:c3', { ops: [{ type: 'forms.create', draft: { kind: 'text', name: 'annex', widgets: fgPlaced(260) } }] }),
      FORMS_LIST,
    ],
  },
  {
    name: 'naming-her-own-group-takes-no-right',
    covers: "Her own group takes no right, the buyer's takes fields:set-group she has, the seller's is Forbidden, by a create and an update.",
    open: FG.designer,
    steps: [
      create('fg:o1', { kind: 'text', name: 'clause', groupId: 'legal', widgets: fgPlaced(20) }),
      create('fg:o2', { kind: 'text', name: 'buyer_address', groupId: 'buyer', widgets: fgPlaced(140) }),
      create('fg:o3', { kind: 'text', name: 'seller_address', groupId: 'seller', widgets: fgPlaced(260) }),
      update('fg:o4', 'clause', { groupId: 'buyer' }),
      update('fg:o5', 'clause', { groupId: 'legal' }),
      update('fg:o6', 'clause', { groupId: 'seller' }),
    ],
  },
  {
    name: 'group-id-null-takes-a-field-out-of-its-group',
    covers: 'null takes a field out of a group she has no right to assign, with form design alone; a field in none stays in none; back in is an assignment again.',
    open: FG.designer,
    steps: [
      update('fg:n1', 'seller_name', { groupId: null }),
      update('fg:n2', 'buyer_name', { groupId: null }),
      update('fg:n3', 'total', { groupId: null }),
      update('fg:n4', 'seller_name', { groupId: 'seller' }),
      update('fg:n5', 'buyer_name', { groupId: 'buyer' }),
      FORMS_LIST,
    ],
  },
  {
    name: 'taking-a-field-out-of-its-group-takes-form-design',
    covers: 'The seller, who may set the seller group but not design the form, is refused null by a verb and by a change.',
    open: FG.seller,
    steps: [
      update('fg:s1', 'seller_name', { groupId: null }),
      applyUpdate('fg:s2', 'seller_name', { groupId: null }),
      FORMS_LIST,
    ],
  },
  {
    name: 'an-empty-group-id-is-refused',
    covers: 'An empty id, by a create and an update, and one past 256 characters are InvalidArg, not no group.',
    steps: [
      create('fg:e1', { kind: 'text', name: 'clause', groupId: '', widgets: fgPlaced(20) }),
      update('fg:e2', 'buyer_name', { groupId: '' }),
      update('fg:e3', 'buyer_name', { groupId: 'g'.repeat(257) }),
      FORMS_LIST,
    ],
  },
  {
    name: 'undo-puts-a-removed-group-back',
    covers: 'Undo puts a removed group back and its undo takes it out again; undo takes an assigned group away and its undo puts it back.',
    open: FG.designer,
    steps: [
      applyUpdate('fg:u1', 'seller_name', { groupId: null }),
      undo('fg:u1u', 'fg:u1'),
      undo('fg:u1r', 'fg:u1u'),
      applyUpdate('fg:u2', 'total', { groupId: 'buyer' }),
      undo('fg:u2u', 'fg:u2'),
      undo('fg:u2r', 'fg:u2u'),
      FORMS_LIST,
    ],
  },
  {
    name: 'undo-of-a-group-change-holds-after-a-later-change',
    covers: 'After a later change to the field, the undo puts the group back by value and keeps the later change.',
    open: FG.designer,
    steps: [
      applyUpdate('fg:l1', 'buyer_name', { groupId: null }),
      applyUpdate('fg:l1l', 'buyer_name', { required: true }),
      undo('fg:l1u', 'fg:l1'),
      applyUpdate('fg:l2', 'total', { groupId: 'buyer' }),
      applyUpdate('fg:l2l', 'total', { required: true }),
      undo('fg:l2u', 'fg:l2'),
      FORMS_LIST,
    ],
  },
  {
    name: 'an-update-that-expects-no-group',
    covers: 'expect: { groupId: null } on a field in a group is a ChangeConflict; on one in none it applies.',
    open: FG.designer,
    steps: [
      applyUpdate('fg:x1', 'seller_name', { groupId: 'buyer' }, { groupId: null }),
      applyUpdate('fg:x2', 'total', { groupId: 'buyer' }, { groupId: null }),
    ],
  },
  {
    name: 'a-copy-of-a-field-in-no-group-is-in-none',
    covers: "A copy of a field in no group is in none, of the buyer's keeps it; a copy of the seller's is Forbidden.",
    open: FG.designer,
    steps: [
      { call: 'forms.copy', fields: [fqn('total'), fqn('buyer_name')], opId: 'fg:cp1' },
      { call: 'forms.copy', fields: [fqn('seller_name')], opId: 'fg:cp2' },
    ],
  },
];

/** One empty 300 × 300 page (object 3), the mark suite's `PAGE_PDF`. */
const MARK_PAGE_PDF = pdfOf([
  '<< /Type /Catalog /Pages 2 0 R >>',
  '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Contents 4 0 R /Resources << >> >>',
  '<< /Length 0 >>\nstream\n\nendstream',
]);

const MARK_DRAWING = '1 0 0 rg 0 0 40 40 re f 0 0 1 rg 40 30 80 10 re f';
/** The rotation suite's `MARK_PDF`: 120 × 40, red over its left third, a blue bar along the rest of its top. */
const MARK_PDF = pdfOf([
  '<< /Type /Catalog /Pages 2 0 R >>',
  '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 120 40] /Contents 4 0 R >>',
  `<< /Length ${MARK_DRAWING.length} >>\nstream\n${MARK_DRAWING}\nendstream`,
]);

const MARKS = {
  png: BANDS_PNG,
  jpeg: BANDS_JPEG,
  pdf: BANDS_PDF,
  twoPage: TWO_PAGE_PDF,
  markPdf: MARK_PDF,
};

const BANDS_BOX = { x: 30, y: 30, width: 150, height: 50 };
const signatureField = (opId: string, name: string, placement: Record<string, unknown> = { box: BANDS_BOX }, styled = false) =>
  create(opId, {
    kind: 'signature',
    name,
    widgets: [
      { page: toPageRef(3), ...placement, ...(styled ? { color: '#1a1a1a', interiorColor: '#eeeeee' } : {}) },
    ],
  });
const mark = (opId: string, name: string, which: Mark): Step => ({
  call: 'forms.setSignatureAppearance',
  field: fqn(name),
  mark: which,
  opId,
});

const SIGNATURE_MARK_CASES: readonly Case[] = [
  {
    name: 'a-png-a-jpeg-and-a-pdf-fill-a-signature-field',
    covers: 'A PNG, a JPEG, a PDF as its bytes and under { pdf } each fill a new signature field: the widget has a mark.',
    steps: [
      signatureField('sm:f1', 'png'),
      mark('sm:m1', 'png', 'png'),
      signatureField('sm:f2', 'jpeg', { box: { ...BANDS_BOX, y: 90 } }),
      mark('sm:m2', 'jpeg', 'jpeg'),
      signatureField('sm:f3', 'pdf', { box: { ...BANDS_BOX, y: 150 } }),
      mark('sm:m3', 'pdf', 'pdf'),
      signatureField('sm:f4', 'keyed', { box: { ...BANDS_BOX, y: 210 } }),
      mark('sm:m4', 'keyed', 'pdfKeyed'),
      FORMS_LIST,
    ],
  },
  {
    name: 'other-bytes-and-two-pages-are-refused',
    covers:
      'Bytes that are no PNG, JPEG or PDF are refused before anything is sent; an image under { pdf } is refused as a PDF; a two-page PDF is refused as bytes and under { pdf }; the field is left without a mark.',
    steps: [
      signatureField('sm:r0', 'sig'),
      mark('sm:r1', 'sig', 'notAPicture'),
      mark('sm:r2', 'sig', 'pngKeyed'),
      mark('sm:r3', 'sig', 'twoPage'),
      mark('sm:r4', 'sig', 'twoPageKeyed'),
      FORMS_LIST,
    ],
  },
  {
    name: 'no-mark-takes-the-mark-out',
    covers: "null takes the mark out of a styled field: the widget has no mark and draws its box again, and its style can change after.",
    steps: [
      signatureField('sm:c0', 'sig', { box: BANDS_BOX }, true),
      mark('sm:c1', 'sig', 'png'),
      mark('sm:c2', 'sig', null),
      FORMS_LIST,
    ],
  },
  {
    name: 'undo-of-a-clear-brings-the-mark-back',
    covers: 'The undo of a clear brings the mark back; its undo takes it out again.',
    steps: [
      signatureField('sm:u0', 'sig'),
      mark('sm:u1', 'sig', 'png'),
      mark('sm:u2', 'sig', null),
      undo('sm:u3', 'sm:u2'),
      FORMS_LIST,
      undo('sm:u4', 'sm:u3'),
      FORMS_LIST,
    ],
  },
  {
    name: 'a-mark-and-no-mark-are-ops-of-one-change',
    covers: 'A mark and no mark travel as ops of one change, which one undo takes back.',
    steps: [
      signatureField('sm:o0', 'a'),
      signatureField('sm:o1', 'b', { box: { ...BANDS_BOX, y: 120 } }),
      mark('sm:o2', 'b', 'png'),
      apply('sm:o3', {
        ops: [
          { type: 'forms.setSignatureAppearance', field: fqn('a'), appearance: BANDS_PNG.slice() },
          { type: 'forms.setSignatureAppearance', field: fqn('b'), appearance: null },
        ],
      }),
      FORMS_LIST,
      undo('sm:o4', 'sm:o3'),
      FORMS_LIST,
    ],
  },
  {
    name: 'no-mark-in-a-field-that-has-none-changes-nothing',
    covers: 'null on a field with no mark leaves its widget as it is.',
    steps: [signatureField('sm:n0', 'sig', { box: BANDS_BOX }, true), mark('sm:n1', 'sig', null), FORMS_LIST],
  },
  {
    name: 'a-field-with-two-boxes-is-filled-and-cleared-in-both',
    covers: 'Both widgets of one signature field get the mark, and both lose it.',
    steps: [
      create('sm:t0', {
        kind: 'signature',
        name: 'twice',
        widgets: [
          { page: toPageRef(3), box: BANDS_BOX },
          { page: toPageRef(3), box: { ...BANDS_BOX, y: 150 } },
        ],
      }),
      mark('sm:t1', 'twice', 'jpeg'),
      FORMS_LIST,
      mark('sm:t2', 'twice', null),
      FORMS_LIST,
    ],
  },
  {
    name: 'a-field-of-another-family-takes-no-mark',
    covers: 'A text field takes no mark and gives none up: InvalidArg both ways.',
    steps: [
      create('sm:x0', { kind: 'text', name: 'text', widgets: [{ page: toPageRef(3), box: BANDS_BOX }] }),
      mark('sm:x1', 'text', 'png'),
      mark('sm:x2', 'text', null),
    ],
  },
];

const MARK_FRAME = { x: 150, y: 20, width: 120, height: 40 };

const WIDGET_ROTATION_CASES: readonly Case[] = [
  {
    name: 'a-mark-in-a-turned-field-is-fitted-into-its-frame',
    covers: 'A mark drawn into a signature field turned 90 has a mark, and its rect is its box with the sides swapped.',
    steps: [
      create('wr:c0', { kind: 'signature', name: 'turned', widgets: [{ page: toPageRef(3), box: { ...MARK_FRAME, y: 120 }, rotation: 90 }] }),
      mark('wr:m0', 'turned', 'markPdfKeyed'),
      FORMS_LIST,
    ],
  },
  {
    name: 'a-turn-turns-the-mark-and-undo-puts-it-back',
    covers:
      "A turn of a marked widget fits the mark again (appearance changed, the mark kept); Acrobat's Orientation, a new frame, fits it as a new field's; two undos put it back upright.",
    steps: [
      create('wr:t0', { kind: 'signature', name: 'marked', widgets: [{ page: toPageRef(3), box: MARK_FRAME }] }),
      mark('wr:t1', 'marked', 'markPdfKeyed'),
      { call: 'forms.updateWidget', widgetOf: 'marked', patch: { rotation: 90 }, opId: 'wr:t2' },
      { call: 'forms.updateWidget', widgetOf: 'marked', patch: { rotation: null, box: '$rect' }, opId: 'wr:t3' },
      create('wr:t4', { kind: 'signature', name: 'fresh', widgets: [{ page: toPageRef(3), box: { x: 40, y: -20, width: 40, height: 120 } }] }),
      mark('wr:t5', 'fresh', 'markPdfKeyed'),
      undo('wr:t6', 'wr:t3'),
      undo('wr:t7', 'wr:t2'),
      { read: 'annotations.list', page: 3 },
      FORMS_LIST,
    ],
  },
];

// --- Cases of the 2026-11-27b catch-up ---------------------------------------

/** `ANYONE_FIELD_TOKENS`, as a case opens with them. */
const AF = Object.fromEntries(
  Object.entries(ANYONE_FIELD_TOKENS).map(([token, { scope, identity }]) => [
    token,
    { scope, identity: identity as Record<string, string> },
  ]),
) as Record<keyof typeof ANYONE_FIELD_TOKENS, Open>;

const afPlaced = (x: number) => [{ page: toPageRef(3), rect: { x, y: 200, width: 100, height: 20 } }];
const setValue = (opId: string, name: string, value: unknown): Step =>
  apply(opId, { ops: [{ type: 'forms.setValue', field: fqn(name), value }] });

/** Who a field is for (`FieldAssignment`), as `runAnyoneFieldsConformance.ts` names them. */
const ANYONE = { kind: 'anyone' } as const;
const UNASSIGNED = { kind: 'unassigned' } as const;
const inGroup = (groupId: string) => ({ kind: 'group', groupId }) as const;

/** `runAnyoneFieldsConformance.ts`: the tests one session runs, on `ANYONE_FIELDS_PDF` (#1166, #1171). */
const ANYONE_FIELD_CASES: readonly Case[] = [
  {
    name: 'the-assignment-reads-from-a-fields-embd-metadata',
    covers:
      "The assignment reads from a field's /EMBD_Metadata, never anyone beside a group or on a signature field.",
    steps: [FORMS_LIST],
  },
  ...(Object.keys(ANYONE_FIELD_TOKENS) as (keyof typeof ANYONE_FIELD_TOKENS)[]).map(
    (token): Case => ({
      name: `fill-rights-${token}`,
      covers: `Every token that may fill in some field fills one in, and no other: ${token}.`,
      open: AF[token],
      steps: ['reference', 'dana_name', 'ada_name', 'sender_note'].map((name, at) =>
        setValue(`af:fill-${token}-${at}`, name, { value: 'x' }),
      ),
    }),
  ),
  {
    name: 'a-field-is-for-one-of-three-and-a-signature-field-never-for-anyone',
    covers:
      "Both members in one write, anyone on a signature field (in a group too), an empty group and a misspelt assignment are refused with InvalidArg; unassigned on a signature field changes nothing; another tool's entry beside a group goes with the group.",
    steps: [
      create('af:n1', { kind: 'text', name: 'x', groupId: 'dana', assignment: ANYONE }),
      update('af:n2', 'reference', { groupId: 'ada', assignment: inGroup('ada') }),
      create('af:n3', { kind: 'signature', name: 'x', assignment: ANYONE }),
      update('af:n4', 'witness_sig', { assignment: ANYONE }),
      update('af:n5', 'dana_sig', { assignment: ANYONE }),
      update('af:n6', 'reference', { assignment: { kind: 'group', groupId: '' } }),
      update('af:n7', 'reference', { assignment: { kind: 'everyone' } }),
      applyUpdate('af:n8', 'reference', { assignment: null }),
      update('af:n9', 'witness_sig', { assignment: UNASSIGNED }),
      update('af:n10', 'both', { groupId: null }),
      FORMS_LIST,
    ],
  },
  {
    name: 'an-assignment-or-the-group-id-shorthand-works-from-any-assignment',
    covers:
      'From a group to anyone, another group, unassigned and anyone again; the shorthand from anyone; a batch; a create with either member or neither.',
    open: AF.sender,
    steps: [
      update('af:w1', 'dana_name', { assignment: ANYONE }),
      update('af:w2', 'dana_name', { assignment: inGroup('ada') }),
      update('af:w3', 'dana_name', { assignment: UNASSIGNED }),
      update('af:w4', 'dana_name', { assignment: ANYONE }),
      update('af:w5', 'reference', { groupId: 'ada' }),
      update('af:w6', 'notes', { groupId: null }),
      apply('af:w7', {
        ops: [
          { type: 'forms.update', field: fqn('ada_name'), patch: { assignment: UNASSIGNED } },
          { type: 'forms.update', field: fqn('both'), patch: { assignment: ANYONE } },
        ],
      }),
      create('af:w8', { kind: 'text', name: 'c1', widgets: afPlaced(20) }),
      create('af:w9', { kind: 'text', name: 'c2', groupId: 'dana', widgets: afPlaced(20) }),
      create('af:w10', { kind: 'text', name: 'c3', groupId: null, widgets: afPlaced(20) }),
      create('af:w11', { kind: 'text', name: 'c4', assignment: inGroup('ada'), widgets: afPlaced(20) }),
      create('af:w12', { kind: 'text', name: 'c5', assignment: ANYONE, widgets: afPlaced(20) }),
      FORMS_LIST,
    ],
  },
  {
    name: 'anyone-takes-set-group-all-a-group-its-own-right-unassigned-form-design',
    covers:
      "A designer who sets Dana's group alone is refused anyone (fields:set-group:all) and Ada's group (by either member), gives Dana's, takes fields to unassigned, and keeps an assignment a field has with no right.",
    open: AF.designer,
    steps: [
      create('af:m1', { kind: 'text', name: 'x', assignment: ANYONE, widgets: afPlaced(20) }),
      update('af:m2', 'sender_note', { assignment: ANYONE }),
      update('af:m3', 'dana_name', { assignment: ANYONE }),
      update('af:m4', 'delivery', { assignment: inGroup('ada') }),
      update('af:m5', 'delivery', { groupId: 'ada' }),
      update('af:m6', 'notes', { assignment: inGroup('dana') }),
      update('af:m7', 'reference', { assignment: UNASSIGNED }),
      update('af:m8', 'ada_name', { groupId: null }),
      update('af:m9', 'delivery', { assignment: ANYONE, required: true }),
      FORMS_LIST,
    ],
  },
  {
    name: 'the-sender-gives-anyone-on-create',
    covers: 'The sender, with fields:set-group:all, makes a field anyone fills in.',
    open: AF.sender,
    steps: [create('af:s1', { kind: 'text', name: 'x', assignment: ANYONE, widgets: afPlaced(20) })],
  },
  {
    name: 'an-undo-puts-the-assignment-back-whole',
    covers: 'An undo puts the assignment back whole, also after a later change to the field, by either member.',
    open: AF.sender,
    steps: (
      [
        ['sender_note', { assignment: ANYONE }],
        ['dana_name', { assignment: ANYONE }],
        ['reference', { groupId: 'ada' }],
        ['notes', { groupId: null }],
      ] as const
    ).flatMap(([name, patch], at) => [
      applyUpdate(`af:u${at}a`, name, patch),
      update(`af:u${at}b`, name, { required: true }),
      undo(`af:u${at}c`, `af:u${at}a`),
    ]).concat([FORMS_LIST]),
  },
  {
    name: 'an-undo-leaves-a-newer-assignment',
    covers: 'An undo leaves a newer assignment as it is and puts the rest back, skipping the assignment.',
    open: AF.sender,
    steps: [
      applyUpdate('af:a1', 'reference', { assignment: UNASSIGNED, alternateName: 'Order number' }),
      update('af:a2', 'reference', { groupId: 'ada' }),
      undo('af:a3', 'af:a1'),
      FORMS_LIST,
    ],
  },
  {
    name: 'an-update-that-expects-an-assignment',
    covers: 'An update that expects an assignment applies only where it holds.',
    open: AF.sender,
    steps: [
      applyUpdate('af:e1', 'sender_note', { required: true }, { assignment: ANYONE }),
      applyUpdate('af:e2', 'reference', { required: true }, { assignment: ANYONE }),
    ],
  },
  {
    name: 'a-copy-keeps-its-assignment',
    covers: 'A copy keeps its assignment for the sender.',
    open: AF.sender,
    steps: [{ call: 'forms.copy', fields: [fqn('reference'), fqn('sender_note')], opId: 'af:c1' }],
  },
  {
    name: 'a-copy-of-one-takes-the-right-to-give-it',
    covers: 'A designer who may not make a field anyone fills in may not copy one.',
    open: AF.designer,
    steps: [{ call: 'forms.copy', fields: [fqn('reference')], opId: 'af:c2' }],
  },
];

// --- Cases of the 2026-11-30 catch-up ---------------------------------------

/** `FIELD_PLACEHOLDER_TOKENS`, as a case opens with them. */
const PH: Record<keyof typeof FIELD_PLACEHOLDER_TOKENS, Open> = {
  everything: { scope: FIELD_PLACEHOLDER_TOKENS.everything },
  designer: { scope: FIELD_PLACEHOLDER_TOKENS.designer },
  filler: { scope: FIELD_PLACEHOLDER_TOKENS.filler },
  reader: { scope: FIELD_PLACEHOLDER_TOKENS.reader },
};

/** Free text in a script written right to left. */
const PH_HEBREW = 'שם מלא';
/** One character outside the basic plane: two code units, a surrogate pair. */
const PH_EMOJI = '\u{1f642}';
/** The longest placeholder, with both in it: 256 code units. */
const PH_LONGEST = `${PH_EMOJI}${PH_HEBREW}`.repeat(32);
const phRect = (row: number) => ({ x: 40, y: 40 + row * 30, width: 200, height: 24 });
const phPlaced = (row: number, extra: Record<string, unknown> = {}) => [
  { page: toPageRef(3), rect: phRect(row), ...extra },
];

/** The placeholders none takes: `runFieldPlaceholderConformance.ts`'s refusals. */
const PH_NONE: readonly unknown[] = [
  '',
  ' ',
  ' hint',
  'hint ',
  '\thint',
  'hint\n',
  'p'.repeat(257),
  'first\u0000second',
  7,
  {},
];

/** Text in any language a write keeps: half made by a create, half by an update. */
const PH_TEXTS: readonly (readonly [string, string])[] = [
  ['made_hebrew', PH_HEBREW],
  ['made_emoji', `${PH_EMOJI} ${PH_EMOJI}`],
  ['made_longest', PH_LONGEST],
  ['made_latin', 'p'.repeat(256)],
  ['made_mixed', `e.g. ${PH_HEBREW} (${PH_EMOJI}) 日付 café`],
  ['made_syntax', 'a(b)\\c <d> [e] /f %g'],
  ['made_lines', 'two\nlines'],
  ['made_control', 'a\u0001b'],
];

/** `runFieldPlaceholderConformance.ts`: the tests one session runs, on `FIELD_PLACEHOLDER_PDF` (#1173). */
const FIELD_PLACEHOLDER_CASES: readonly Case[] = [
  {
    name: 'a-placeholder-reads-from-embd-metadata-on-any-kind-of-field',
    covers:
      'A placeholder reads beside a group and a purpose, in Hebrew as another writer stores it, on a dropdown and a signature field; one with space around it reads as none; it is no value.',
    open: PH.reader,
    steps: [FORMS_LIST],
  },
  {
    name: 'a-create-names-a-placeholder-on-every-kind',
    covers: 'Each kind takes a placeholder on create; left out or null, none; the new text field is empty.',
    open: PH.designer,
    steps: (
      [
        ['text', 'made_text', 'e.g. NL12 ABCD 0123 4567 89'],
        ['checkbox', 'made_checkbox', 'Tick to agree'],
        ['radio', 'made_radio', 'Pick one'],
        ['combobox', 'made_dropdown', 'Pick a day'],
        ['listbox', 'made_list', 'Pick any'],
        ['pushbutton', 'made_button', 'Your initials'],
        ['signature', 'made_signature', 'Sign here'],
        ['text', 'made_plain', undefined],
        ['text', 'made_none', null],
      ] as const
    )
      .map(([kind, name, placeholder], row): Step =>
        create(`ph:c${row}`, {
          kind,
          name,
          ...(placeholder === undefined ? {} : { placeholder }),
          widgets: phPlaced(row, kind === 'radio' ? { exportValue: 'one' } : {}),
        }),
      )
      .concat([FORMS_LIST]),
  },
  {
    name: 'an-update-sets-a-placeholder-keeps-it-and-null-takes-it-away',
    covers:
      'An update sets and replaces a placeholder, keeps it when left out, takes it away with null (form design alone, in a group she may not assign), and none is no change; a purpose and a placeholder are two facts.',
    open: PH.designer,
    steps: [
      update('ph:u1', 'plain', { placeholder: 'Your answer' }),
      update('ph:u2', 'plain', { placeholder: 'One line' }),
      update('ph:u3', 'plain', { required: true }),
      update('ph:u4', 'iban', { placeholder: null }),
      update('ph:u5', 'iban', { placeholder: null }),
      update('ph:u6', 'spaced', { placeholder: null }),
      update('ph:u7', 'email', { purpose: 'work-email' }),
      update('ph:u8', 'email', { placeholder: 'you@work.example' }),
      update('ph:u9', 'sign_here', { placeholder: 'Changed' }),
      update('ph:u10', 'choice', { placeholder: 'Changed' }),
      FORMS_LIST,
    ],
  },
  {
    name: 'a-placeholder-that-is-none-is-refused',
    covers:
      'Empty, blank, space at either end, past 256 characters, a NUL, a number and an object are refused with InvalidArg by an update, a change op and a create, and nothing is written.',
    open: PH.designer,
    steps: PH_NONE.flatMap((placeholder, at): Step[] => [
      update(`ph:r${at}a`, 'iban', { placeholder }),
      applyUpdate(`ph:r${at}b`, 'iban', { placeholder }),
      create(`ph:r${at}c`, { kind: 'text', name: 'never_made', placeholder }),
    ]).concat([FORMS_LIST]),
  },
  {
    name: 'text-in-any-language-survives-a-write',
    covers:
      "Right to left, a surrogate pair, the longest, syntax characters, a line break and a control character are kept, by a create and by an update; the fixture's own goes through a write unchanged.",
    open: PH.designer,
    steps: PH_TEXTS.flatMap(([name, placeholder], row): Step[] =>
      row % 2 === 0
        ? [create(`ph:t${row}a`, { kind: 'text', name, placeholder, widgets: phPlaced(row) })]
        : [
            create(`ph:t${row}a`, { kind: 'text', name, widgets: phPlaced(row) }),
            update(`ph:t${row}b`, name, { placeholder }),
          ],
    ).concat([update('ph:t9', 'hebrew', { required: true }), FORMS_LIST]),
  },
  {
    name: 'a-fill-leaves-the-placeholder',
    covers: 'A fill leaves the placeholder, and emptied the field holds no value.',
    open: PH.filler,
    steps: [
      setValue('ph:f1', 'email', { value: 'dana@example.com' }),
      setValue('ph:f2', 'email', { value: '' }),
      setValue('ph:f3', 'hebrew', { value: 'Dana' }),
      FORMS_LIST,
    ],
  },
  {
    name: 'undo-puts-a-placeholder-back',
    covers:
      'Undo puts a placeholder back and its undo sets it again; after a later change it goes back by value; the undo of a create with one takes the field away and its undo makes it again.',
    open: PH.designer,
    steps: [
      applyUpdate('ph:d1', 'iban', { placeholder: PH_HEBREW }),
      undo('ph:d2', 'ph:d1'),
      undo('ph:d3', 'ph:d2'),
      applyUpdate('ph:d4', 'sign_here', { placeholder: null }),
      update('ph:d5', 'sign_here', { required: true }),
      undo('ph:d6', 'ph:d4'),
      apply('ph:d7', {
        ops: [
          {
            type: 'forms.create',
            draft: { kind: 'text', name: 'made', placeholder: PH_EMOJI, widgets: phPlaced(0) },
          },
        ],
      }),
      undo('ph:d8', 'ph:d7'),
      undo('ph:d9', 'ph:d8'),
      FORMS_LIST,
    ],
  },
  {
    name: 'an-update-that-expects-a-placeholder',
    covers: 'An update that expects a placeholder applies only to a field that has it; none is expected as null.',
    open: PH.designer,
    steps: [
      applyUpdate('ph:e1', 'iban', { placeholder: 'Changed' }, { placeholder: null }),
      applyUpdate('ph:e2', 'iban', { placeholder: 'Changed' }, { placeholder: 'another' }),
      applyUpdate('ph:e3', 'iban', { placeholder: 'Changed' }, { placeholder: 'NL12 ABCD 0123 4567 89' }),
      applyUpdate('ph:e4', 'plain', { placeholder: 'Changed' }, { placeholder: null }),
      FORMS_LIST,
    ],
  },
  {
    name: 'a-copy-keeps-a-placeholder',
    covers: 'A copy keeps a placeholder, the longest and one in Hebrew; one with space around it stays none.',
    open: PH.designer,
    steps: [
      update('ph:k1', 'plain', { placeholder: PH_LONGEST }),
      {
        call: 'forms.copy',
        fields: ['email', 'plain', 'hebrew', 'spaced', 'sign_here'].map(fqn),
        opId: 'ph:k2',
      },
    ],
  },
  ...(['filler', 'reader'] as const).map(
    (token): Case => ({
      name: `it-takes-form-design-${token}`,
      covers: `A placeholder takes form design: refused for the ${token}, who reads it.`,
      open: PH[token],
      steps: [
        update(`ph:x-${token}1`, 'plain', { placeholder: 'hint' }),
        update(`ph:x-${token}2`, 'iban', { placeholder: null }),
        applyUpdate(`ph:x-${token}3`, 'plain', { placeholder: 'hint' }),
        create(`ph:x-${token}4`, { kind: 'text', name: 'never_made', placeholder: 'hint' }),
        FORMS_LIST,
      ],
    }),
  ),
];

/** `runFieldLocksConformance.ts`: the reads and fills one session runs, on `FIELD_LOCKS_PDF` (#1168, #1180). */
const FIELD_LOCK_CASES: readonly Case[] = [
  {
    name: 'a-field-read-names-the-signature-that-locked-it',
    covers: 'A field read names the signature that locked it, read-only or not; a field no lock covers names none.',
    steps: [FORMS_LIST],
  },
  {
    name: 'a-fill-of-a-locked-field-is-refused',
    covers: "A fill of a field the seal's FieldMDP locks is refused with ProtectedDocument; a free one is filled.",
    steps: [setValue('fl:f1', 'text', { value: 'x' }), setValue('fl:f2', 'free', { value: 'x' }), FORMS_LIST],
  },
];


/** `PICTURE_BUTTON_TOKENS`, as a case opens with them. */
const PB = Object.fromEntries(
  Object.entries(PICTURE_BUTTON_TOKENS).map(([token, { scope, identity }]) => [
    token,
    { scope, identity: identity as Record<string, string> },
  ]),
) as Record<keyof typeof PICTURE_BUTTON_TOKENS, Open>;

/** A free box in the right column of `PICTURE_BUTTON_PDF`, as the runner places one. */
const pbBox = (row: number) => ({ x: 300, y: 40 + row * 40, width: 90, height: 30 });
/** A new push button with a widget per layout given, each in its own free box. */
const pictureButton = (opId: string, name: string, layouts: readonly string[], first = 0): Step =>
  create(opId, {
    kind: 'pushbutton',
    name,
    widgets: layouts.map((layout, at) => ({ page: toPageRef(3), box: pbBox(first + at), layout })),
  });
const picture = (opId: string, name: string, image: Mark): Step => ({
  call: 'forms.setButtonImage',
  field: fqn(name),
  image,
  opId,
});
const ALL_LAYOUTS = [
  'caption',
  'image',
  'caption-below',
  'caption-above',
  'caption-right',
  'caption-left',
  'caption-over',
] as const;

/**
 * `runPictureButtonConformance.ts`: the tests one session runs whose
 * outcome crosses the worker boundary, on `PICTURE_BUTTON_PDF`. What a
 * widget draws, what a saved file holds, a signing's lock, and an export
 * carried into another document are `crates/epdf-engine/tests/picture_buttons.rs`'s.
 */
const PICTURE_BUTTON_CASES: readonly Case[] = [
  {
    name: 'a-widget-reads-its-layout-and-a-push-button-whether-it-holds-a-picture',
    covers: "All seven layouts, the default and one past them read; a push button reads hasImage, another kind has no such fact.",
    open: PB.reader,
    steps: [FORMS_LIST],
  },
  {
    name: 'a-create-and-a-widget-update-write-any-layout',
    covers: 'A create writes each of the seven layouts, a button left without one reads caption, and a widget update writes another.',
    steps: [
      pictureButton('pb:l1', 'made', ALL_LAYOUTS),
      create('pb:l2', { kind: 'pushbutton', name: 'plain', widgets: [{ page: toPageRef(3), box: pbBox(8) }] }),
      { call: 'forms.updateWidget', widgetOf: 'made', patch: { layout: 'caption-left' }, opId: 'pb:l3' },
      FORMS_LIST,
    ],
  },
  {
    name: 'a-layout-goes-on-a-push-button-only',
    covers: "A layout on another kind's widget is refused, its row's null is no change, and a push button's null is refused.",
    steps: [
      create('pb:k1', {
        kind: 'text',
        name: 'laid_out_text',
        widgets: [{ page: toPageRef(3), box: pbBox(0), layout: 'image' }],
      }),
      { call: 'forms.updateWidget', widgetOf: 'text_field', patch: { layout: 'image' }, opId: 'pb:k2' },
      { call: 'forms.updateWidget', widgetOf: 'text_field', patch: { layout: null }, opId: 'pb:k3' },
      { call: 'forms.updateWidget', widgetOf: 'layout_none', patch: { layout: null }, opId: 'pb:k4' },
      FORMS_LIST,
    ],
  },
  ...(['png', 'jpeg', 'pdf'] as const).map(
    (format): Case => ({
      name: `a-${format}-becomes-the-picture-of-every-widget`,
      covers: `A ${format} becomes the picture of every widget of a new push button, whose layouts stay.`,
      steps: [pictureButton('pb:f1', 'initials', ['image', 'image']), picture('pb:f2', 'initials', format), FORMS_LIST],
    }),
  ),
  {
    name: 'null-takes-the-picture-out',
    covers: "null takes the picture out; again it leaves a field with none as it is; another app's icon comes out the same way.",
    steps: [
      pictureButton('pb:n1', 'initials', ['image']),
      picture('pb:n2', 'initials', 'png'),
      picture('pb:n3', 'initials', null),
      picture('pb:n4', 'initials', null),
      picture('pb:n5', 'acrobat_image', null),
      FORMS_LIST,
    ],
  },
  {
    name: 'each-widget-keeps-its-layout',
    covers: 'A button with an image widget and a caption widget takes the picture in both; each keeps its layout.',
    steps: [pictureButton('pb:m1', 'mixed', ['image', 'caption']), picture('pb:m2', 'mixed', 'png'), FORMS_LIST],
  },
  {
    name: 'the-picture-is-one-drawing-for-buttons-marks-and-stamps',
    covers: 'Three buttons, two signature marks and a stamp of one PNG: the later ones place the drawing the first made.',
    steps: [
      pictureButton('pb:s1', 'one', ['image'], 0),
      picture('pb:s2', 'one', 'png'),
      pictureButton('pb:s3', 'two', ['image'], 1),
      picture('pb:s4', 'two', 'png'),
      pictureButton('pb:s5', 'three', ['image'], 2),
      picture('pb:s6', 'three', 'png'),
      create('pb:s7', { kind: 'signature', name: 'mark_one', widgets: [{ page: toPageRef(3), box: pbBox(4) }] }),
      mark('pb:s8', 'mark_one', 'png'),
      create('pb:s9', { kind: 'signature', name: 'mark_two', widgets: [{ page: toPageRef(3), box: pbBox(5) }] }),
      mark('pb:s10', 'mark_two', 'png'),
      apply('pb:s11', {
        ops: [
          {
            type: 'annotations.create',
            page: toPageRef(3),
            data: { subtype: 'stamp', box: { x: 420, y: 40, width: 90, height: 30 } },
            resources: { appearance: BANDS_PNG.slice() },
          },
        ],
      }),
      FORMS_LIST,
    ],
  },
  {
    name: 'it-takes-a-push-button-and-a-picture',
    covers: 'Another kind is refused both ways, a field the form lacks is not found, and a two-page PDF or other bytes are no picture.',
    steps: [
      picture('pb:r1', 'text_field', 'png'),
      picture('pb:r2', 'text_field', null),
      picture('pb:r3', 'sig_field', 'png'),
      picture('pb:r4', 'sig_field', null),
      picture('pb:r5', 'nowhere', 'png'),
      picture('pb:r6', 'layout_1', 'twoPage'),
      picture('pb:r7', 'layout_1', 'notAPicture'),
      FORMS_LIST,
    ],
  },
  {
    name: 'it-is-one-change-with-one-undo',
    covers: 'The picture as an op of a change, one forms.updated; its undo takes it out, and that undo puts it back.',
    steps: [
      apply('picture-1', {
        ops: [{ type: 'forms.setButtonImage', field: fqn('layout_1'), image: BANDS_PNG.slice() }],
      }),
      undo('pb:u1', 'picture-1'),
      FORMS_LIST,
      undo('pb:u2', 'pb:u1'),
      FORMS_LIST,
    ],
  },
  {
    name: 'it-is-filling-in-the-buyer',
    covers: "The buyer fills in the buyer's image field and no one else's.",
    open: PB.buyer,
    steps: [
      picture('pb:b1', 'buyer_initials', 'png'),
      picture('pb:b2', 'seller_initials', 'png'),
      picture('pb:b3', 'layout_1', 'png'),
    ],
  },
  {
    name: 'it-is-filling-in-the-filler',
    covers: 'doc.forms.fill fills in any image field.',
    open: PB.filler,
    steps: [picture('pb:b4', 'seller_initials', 'png')],
  },
  {
    name: 'it-is-filling-in-the-reader',
    covers: 'A reader fills in nothing.',
    open: PB.reader,
    steps: [picture('pb:b5', 'layout_1', 'png')],
  },
  {
    name: 'a-place-added-later-shows-the-picture',
    covers: "addWidget gives a push button's new place its picture, in the layout it names.",
    steps: [
      pictureButton('pb:a1', 'initials', ['image']),
      picture('pb:a2', 'initials', 'png'),
      { call: 'forms.addWidget', field: fqn('initials'), placement: { page: toPageRef(3), box: pbBox(1), layout: 'image' }, opId: 'pb:a3' },
      FORMS_LIST,
    ],
  },
  {
    name: 'a-place-added-without-a-layout-keeps-the-picture',
    covers: 'A place added without a layout shows its caption and holds the picture.',
    steps: [
      pictureButton('pb:w1', 'initials', ['image']),
      picture('pb:w2', 'initials', 'png'),
      { call: 'forms.addWidget', field: fqn('initials'), placement: { page: toPageRef(3), box: pbBox(1) }, opId: 'pb:w3' },
      FORMS_LIST,
    ],
  },
  {
    name: 'undoing-the-added-place',
    covers: 'Undoing the added place takes it away; the picture stays in the others.',
    steps: [
      pictureButton('pb:p1', 'initials', ['image']),
      picture('pb:p2', 'initials', 'png'),
      { call: 'forms.addWidget', field: fqn('initials'), placement: { page: toPageRef(3), box: pbBox(1), layout: 'image' }, opId: 'place-2' },
      undo('pb:p3', 'place-2'),
      FORMS_LIST,
    ],
  },
  {
    name: 'a-merged-field-splits-for-a-new-place',
    covers: 'A field and widget in one object split for a new place, and both show the picture.',
    steps: [
      picture('pb:x1', 'layout_1', 'png'),
      { call: 'forms.addWidget', field: fqn('layout_1'), placement: { page: toPageRef(3), box: pbBox(1), layout: 'image' }, opId: 'pb:x2' },
      FORMS_LIST,
    ],
  },
  {
    name: 'a-copy-keeps-the-picture-with-its-value',
    covers: 'A copy keeps the picture with its value and its layout always; one without values keeps the layout alone.',
    steps: [
      pictureButton('pb:c1', 'initials', ['image']),
      picture('pb:c2', 'initials', 'png'),
      { call: 'forms.copy', fields: [fqn('initials')], offset: { x: 0, y: 40 }, opId: 'pb:c3' },
      { call: 'forms.copy', fields: [fqn('initials')], offset: { x: 0, y: 80 }, values: false, opId: 'pb:c4' },
      FORMS_LIST,
    ],
  },
];

/** `IMAGE_FIELD_TOKENS`, as a case opens with them. */
const IF: Record<keyof typeof IMAGE_FIELD_TOKENS, Open> = {
  everything: { scope: IMAGE_FIELD_TOKENS.everything, identity: {} },
  designer: { scope: IMAGE_FIELD_TOKENS.designer, identity: {} },
  filler: { scope: IMAGE_FIELD_TOKENS.filler, identity: {} },
  reader: { scope: IMAGE_FIELD_TOKENS.reader, identity: {} },
};
/** A free box in the right column of `IMAGE_FIELD_PDF`, as the runner places one. */
const ifBox = (row: number) => ({ x: 300, y: 40 + row * 40, width: 90, height: 30 });
/** A new image field with a widget per row given, icon only (the runner's `imageField`). */
const imageField = (opId: string, name: string, rows: readonly number[]): Step =>
  create(opId, {
    kind: 'pushbutton',
    name,
    takesImage: true,
    widgets: rows.map((row) => ({ page: toPageRef(3), box: ifBox(row), layout: 'image' })),
  });
const IF_NEXT_PAGE = { type: 'named', name: 'NextPage' } as const;
const IF_IMPORT = { type: 'javascript', script: 'event.target.buttonImportIcon();' } as const;
/** `IMAGE_FIELD_PDF`'s fields, by object number: the first is 7 (`FIRST_FIELD`), and kids follow their field. */
const IF_MIXED_FIRST_WIDGET = 18;

/**
 * `runImageFieldConformance.ts`: the tests one session runs, on
 * `IMAGE_FIELD_PDF` (#1177). What a saved file holds, an export carried
 * into another document, and the signed page are
 * `crates/epdf-engine/tests/image_fields.rs`'s; it opens the signed page and
 * the blank one from `fixtures`.
 */
const IMAGE_FIELD_CASES: readonly Case[] = [
  {
    name: 'a-push-button-reads-the-fact-from-its-widgets-press',
    covers:
      "Each push button reads takesImage from its widgets' press, as Acrobat decides it; a logo holds an image and takes none; another kind has no such fact.",
    open: IF.reader,
    steps: [FORMS_LIST],
  },
  {
    name: 'a-create-writes-the-script-on-every-widget',
    covers: 'A create with takesImage writes the script as each widget\'s activation action; left out or false, a button has no press.',
    open: IF.designer,
    steps: [
      imageField('if:c1', 'photo', [0, 1]),
      create('if:c2', { kind: 'pushbutton', name: 'plain_1', widgets: [{ page: toPageRef(3), box: ifBox(2), layout: 'image' }] }),
      create('if:c3', {
        kind: 'pushbutton',
        name: 'plain_2',
        takesImage: false,
        widgets: [{ page: toPageRef(3), box: ifBox(2), layout: 'image' }],
      }),
      FORMS_LIST,
    ],
  },
  {
    name: 'an-update-makes-a-button-an-image-field',
    covers:
      'true makes a button an image field and leaves a logo its picture; a field that is one keeps its press where it is; other events stay; a widget without the script gets it; a write that leaves it out keeps it.',
    open: IF.designer,
    steps: [
      update('if:u1', 'plain_button', { takesImage: true }),
      update('if:u2', 'logo', { takesImage: true }),
      update('if:u3', 'on_mouse_up', { takesImage: true }),
      update('if:u4', 'other_events', { takesImage: true }),
      update('if:u5', 'mixed_boxes', { takesImage: true }),
      update('if:u6', 'plain_button', { required: true }),
      FORMS_LIST,
    ],
  },
  {
    name: 'false-takes-the-script-off-where-the-press-is-exactly-it',
    covers:
      "false takes the script off where the press is exactly it, leaves a widget's other events, and leaves any other press: another action, the script and more, the script on both events.",
    open: IF.designer,
    steps: [
      ...['Image10_af_image', 'on_mouse_up', 'spaced_script', 'two_boxes', 'other_events'].map((name, at) =>
        update(`if:f${at}`, name, { takesImage: false }),
      ),
      ...['submit_icon', 'other_script', 'more_statements', 'chained', 'both_events', 'mixed_boxes'].map(
        (name, at) => update(`if:g${at}`, name, { takesImage: false }),
      ),
      FORMS_LIST,
    ],
  },
  {
    name: 'it-follows-the-image',
    covers: 'An image field made a button keeps the picture it holds.',
    open: IF.designer,
    steps: [update('if:i1', 'logo', { takesImage: true }), update('if:i2', 'logo', { takesImage: false }), FORMS_LIST],
  },
  {
    name: 'true-is-refused-while-a-press-runs-another-action',
    covers:
      "true is refused while a widget's press runs another action, by update and as a change; one widget in the way refuses the whole write; with the action gone, it is free.",
    open: IF.everything,
    steps: [
      ...['submit_icon', 'other_script', 'more_statements', 'chained', 'both_events'].flatMap((name, at) => [
        update(`if:r${at}a`, name, { takesImage: true }),
        applyUpdate(`if:r${at}b`, name, { takesImage: true }),
      ]),
      create('if:r5', {
        kind: 'pushbutton',
        name: 'half',
        widgets: [
          { page: toPageRef(3), box: ifBox(0), layout: 'image' },
          { page: toPageRef(3), box: ifBox(1), layout: 'image', actions: { activate: IF_NEXT_PAGE } },
        ],
      }),
      update('if:r6', 'half', { takesImage: true }),
      FORMS_LIST,
      { call: 'forms.updateWidget', widgetOf: 'half', widgetAt: 1, patch: { actions: { activate: null } }, opId: 'if:r7' },
      update('if:r8', 'half', { takesImage: true }),
      FORMS_LIST,
    ],
  },
  {
    name: 'a-button-with-no-widget-has-nowhere-to-keep-it',
    covers: 'A button with no widget refuses true and takes false; placed, it can be one; a create of one with none is refused.',
    open: IF.designer,
    steps: [
      create('if:w1', { kind: 'pushbutton', name: 'no_box' }),
      update('if:w2', 'no_box', { takesImage: true }),
      update('if:w3', 'no_box', { takesImage: false }),
      { call: 'forms.addWidget', field: fqn('no_box'), placement: { page: toPageRef(3), box: ifBox(0), layout: 'image' }, opId: 'if:w4' },
      update('if:w5', 'no_box', { takesImage: true }),
      create('if:w6', { kind: 'pushbutton', name: 'never_made', takesImage: true }),
      FORMS_LIST,
    ],
  },
  {
    name: 'one-write-has-one-author-for-each-press',
    covers: 'The fact beside a press action of a placement is refused, true or false; another event of the widget goes beside it.',
    open: IF.everything,
    steps: [
      ...[true, false].flatMap((takesImage) =>
        [{ activate: IF_NEXT_PAGE }, { mouseUp: IF_NEXT_PAGE }, { activate: null }, { activate: IF_IMPORT }].map(
          (actions, at): Step =>
            create(`if:a${takesImage ? 't' : 'f'}${at}`, {
              kind: 'pushbutton',
              name: 'never_made',
              takesImage,
              widgets: [{ page: toPageRef(3), box: ifBox(0), layout: 'image', actions }],
            }),
        ),
      ),
      create('if:a9', {
        kind: 'pushbutton',
        name: 'with_focus',
        takesImage: true,
        widgets: [{ page: toPageRef(3), box: ifBox(0), layout: 'image', actions: { focus: IF_NEXT_PAGE } }],
      }),
      FORMS_LIST,
    ],
  },
  {
    name: 'it-goes-on-a-push-button-only-as-true-or-false',
    covers: 'The fact on another kind is refused by update, as a change and on create; a value that is not true or false is refused.',
    open: IF.everything,
    steps: [
      ...[true, false].flatMap((takesImage, at): Step[] => [
        update(`if:k${at}a`, 'text_field', { takesImage }),
        applyUpdate(`if:k${at}b`, 'text_field', { takesImage }),
        create(`if:k${at}c`, { kind: 'text', name: 'never_made', takesImage }),
      ]),
      ...['yes', 1, null, {}].map((takesImage, at) => update(`if:v${at}`, 'plain_button', { takesImage })),
      FORMS_LIST,
    ],
  },
  {
    name: 'it-takes-form-design-and-no-right-to-write-scripts',
    covers: 'Form design writes the fact without the right to write scripts; the same script written as an action is a script.',
    open: IF.designer,
    steps: [
      imageField('if:d1', 'photo', [0]),
      create('if:d2', {
        kind: 'pushbutton',
        name: 'never_made',
        widgets: [{ page: toPageRef(3), box: ifBox(1), actions: { activate: IF_IMPORT } }],
      }),
      FORMS_LIST,
    ],
  },
  {
    name: 'a-filler-writes-no-fact',
    covers: 'The fact is form design: a filler is refused it both ways and as a change.',
    open: IF.filler,
    steps: [
      update('if:d3', 'plain_button', { takesImage: true }),
      update('if:d4', 'Image10_af_image', { takesImage: false }),
      applyUpdate('if:d5', 'plain_button', { takesImage: true }),
      FORMS_LIST,
    ],
  },
  {
    name: 'a-widget-added-to-an-image-field-gets-the-script',
    covers: "A widget added to an image field gets the script, to a button none; one that names a press of its own keeps it and the field is a button.",
    open: IF.designer,
    steps: [
      { call: 'forms.addWidget', field: fqn('Image10_af_image'), placement: { page: toPageRef(3), box: ifBox(0), layout: 'image' }, opId: 'if:n1' },
      { call: 'forms.addWidget', field: fqn('logo'), placement: { page: toPageRef(3), box: ifBox(1) }, opId: 'if:n2' },
      {
        call: 'forms.addWidget',
        field: fqn('on_mouse_up'),
        placement: { page: toPageRef(3), box: ifBox(2), actions: { activate: IF_NEXT_PAGE } },
        opId: 'if:n3',
      },
      FORMS_LIST,
    ],
  },
  {
    name: 'it-is-one-change-an-undo-takes-the-script-off-again',
    covers:
      'One forms.updated; the undo takes the script off where the update wrote it and its undo puts it back; taking it off undone puts it back where it was; a create and an added widget undone.',
    open: IF.designer,
    steps: [
      apply('fact-1', { ops: [{ type: 'forms.update', field: fqn('mixed_boxes'), patch: { takesImage: true } }] }),
      undo('if:o1', 'fact-1'),
      FORMS_LIST,
      undo('if:o2', 'if:o1'),
      FORMS_LIST,
      update('fact-2', 'on_mouse_up', { takesImage: false }),
      undo('if:o3', 'fact-2'),
      apply('fact-3', {
        ops: [
          {
            type: 'forms.create',
            draft: { kind: 'pushbutton', name: 'photo', takesImage: true, widgets: [{ page: toPageRef(3), box: ifBox(0), layout: 'image' }] },
          },
        ],
      }),
      undo('if:o4', 'fact-3'),
      { call: 'forms.addWidget', field: fqn('Image10_af_image'), placement: { page: toPageRef(3), box: ifBox(1), layout: 'image' }, opId: 'fact-4' },
      undo('if:o5', 'fact-4'),
      FORMS_LIST,
    ],
  },
  {
    name: 'an-update-expects-the-fact-and-an-undo-that-cannot-hold-leaves-it',
    covers:
      "An update that expects takesImage applies only to a field that has it; made a button, then given another press, the undo leaves the fact alone.",
    open: IF.everything,
    steps: [
      applyUpdate('if:e1', 'plain_button', { required: true }, { takesImage: true }),
      applyUpdate('if:e2', 'plain_button', { required: true }, { takesImage: false }),
      update('off', 'Image10_af_image', { takesImage: false }),
      { call: 'forms.updateWidget', widgetOf: 'Image10_af_image', patch: { actions: { activate: IF_NEXT_PAGE } }, opId: 'if:e3' },
      undo('if:e4', 'off'),
      FORMS_LIST,
    ],
  },
  ...(['designer', 'everything'] as const).map(
    (token): Case => ({
      name: `a-copy-is-an-image-field-too-${token}`,
      covers: `A copy of an image field is one, with the ${token === 'designer' ? 'designer\'s' : 'whole'} scope; a logo's copy is a button.`,
      open: IF[token],
      steps: [
        { call: 'forms.copy', fields: [fqn('Image10_af_image'), fqn('on_mouse_up')], offset: { x: 260, y: 0 }, opId: 'if:p1' },
        { call: 'forms.copy', fields: [fqn('logo')], offset: { x: 260, y: 0 }, opId: 'if:p2' },
        FORMS_LIST,
      ],
    }),
  ),
  {
    name: 'a-copy-without-the-right-leaves-a-script-that-is-no-fact',
    covers:
      'Without the right to write scripts, a script that is not the fact is left out and listed; one widget of a button, copied alone, is what that widget makes it.',
    open: IF.designer,
    steps: [
      { call: 'forms.copy', fields: [fqn('more_statements'), fqn('mixed_boxes')], offset: { x: 260, y: 0 }, opId: 'if:q1' },
      {
        call: 'forms.copy',
        fields: [fqn('mixed_boxes')],
        widgets: [annot(IF_MIXED_FIRST_WIDGET)],
        offset: { x: 260, y: 40 },
        opId: 'if:q2',
      },
      FORMS_LIST,
    ],
  },
];

/** `BLANK_PDF` of `runImageFieldConformance.ts`: a page with no form, where a bundle is imported. */
const IMAGE_FIELD_BLANK_PDF = pdfOf([
  '<< /Type /Catalog /Pages 2 0 R >>',
  '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << >> >>',
  '<< /Length 0 >>\nstream\n\nendstream',
]);

// --- `runFormPredictionConformance.ts`, recorded -----------------------------

/** A runner test's name as a case name. */
const caseNameOf = (test: string) =>
  test
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-|-$/g, '');

/**
 * Every test of `runFormPredictionConformance.ts`, as the worker saw it
 * (#1177). The runner itself runs, its assertions included, so a
 * prediction that disagrees with the TypeScript engine stops the
 * generator; each test gets a document of its own (the runner's
 * `beforeAll` runs before each, its `afterAll` after), and what crossed the
 * worker boundary while it ran is its one step. The Rust runner replays it:
 * what the Rust engine answers to the writes and reads a prediction is held
 * to.
 */
/** A UUID of version 4: the op id the forms service makes up for a write that names none. */
const UUID_V4 = /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;

/**
 * `exchanges` with each op id the forms service made up, in its requests and
 * in the answers that name it, as `pred-op-<n>` in the order they first
 * appear: the runner names none, and the vector must be the same on every
 * run.
 */
function withFixedOpIds(exchanges: Exchange[]): Exchange[] {
  const fixed = new Map<string, string>();
  const walk = (value: unknown): unknown => {
    if (typeof value === 'string' && UUID_V4.test(value)) {
      if (!fixed.has(value)) fixed.set(value, `pred-op-${fixed.size + 1}`);
      return fixed.get(value);
    }
    if (Array.isArray(value)) return value.map(walk);
    if (value === null || typeof value !== 'object') return value;
    return Object.fromEntries(Object.entries(value).map(([key, entry]) => [key, walk(entry)]));
  };
  return exchanges.map((exchange) => walk(exchange) as Exchange);
}

async function recordFormPrediction(): Promise<unknown[]> {
  const tests: { name: string; body: () => void | Promise<void> }[] = [];
  let before: (() => void | Promise<void>) | undefined;
  let after: (() => void | Promise<void>) | undefined;
  const fail = (message: string) => {
    throw new Error(`form prediction: ${message}`);
  };
  const json = (value: unknown) => JSON.parse(JSON.stringify(value ?? null)) as unknown;
  const expect = ((actual: unknown) => ({
    toBe: (expected: unknown) => {
      if (!Object.is(actual, expected)) fail(`${JSON.stringify(actual)} is not ${JSON.stringify(expected)}`);
    },
    toEqual: (expected: unknown) => {
      if (!isDeepStrictEqual(json(actual), json(expected))) {
        fail(`${JSON.stringify(actual)} does not equal ${JSON.stringify(expected)}`);
      }
    },
  })) as unknown as ConformanceTestRunner['expect'];
  const runner: ConformanceTestRunner = {
    describe: (_name, body) => body(),
    test: (name, body) => void tests.push({ name, body }),
    beforeAll: (body) => void (before = body),
    afterAll: (body) => void (after = body),
    expect,
  };
  let take: () => Exchange[] = () => [];
  runFormPredictionConformance(runner, {
    label: 'recorded',
    makeEngine: () => {
      const recording = recordingEngine();
      take = recording.take;
      // The main thread's engine, whose handles are the core's by another declaration.
      return recording.engine as unknown as Engine;
    },
    open: (engine) =>
      engine.open(
        { kind: 'bytes', id: 'form-prediction', bytes: PREDICTION_FIXTURE_PDF.slice() },
        { scope: ['*'] },
      ),
  });
  const cases: unknown[] = [];
  const names = new Set<string>();
  for (const test of tests) {
    const name = caseNameOf(test.name);
    if (names.has(name)) throw new Error(`form-prediction.json: duplicate case ${name}`);
    names.add(name);
    await before!();
    // The open and the runner's own page list are the Rust runner's to do.
    take();
    try {
      await test.body();
    } catch (error) {
      throw new Error(`form prediction: ${test.name}: ${error instanceof Error ? error.message : String(error)}`);
    }
    const exchanges = withFixedOpIds(take());
    await after!();
    cases.push({ name, covers: test.name, steps: [{ exchanges }] });
  }
  return cases;
}

const CATCHUP_GROUPS: readonly Group[] = [
  {
    file: 'field-purpose-format.json',
    kind: 'forms.purposeAndFormat',
    fixture: { name: 'FIELD_PURPOSE_FORMAT_PDF', bytes: FIELD_PURPOSE_FORMAT_PDF },
    cases: PURPOSE_FORMAT_CASES,
  },
  {
    file: 'field-groups.json',
    kind: 'forms.fieldGroups',
    fixture: { name: 'FIELD_GROUPS_PDF', bytes: FIELD_GROUPS_PDF },
    cases: FIELD_GROUP_CASES,
  },
  {
    file: 'signature-mark.json',
    kind: 'forms.signatureMark',
    fixture: { name: 'PAGE_PDF', bytes: MARK_PAGE_PDF },
    fixtures: MARKS,
    cases: SIGNATURE_MARK_CASES,
  },
  {
    file: 'widget-rotation.json',
    kind: 'forms.widgetRotation.mark',
    fixture: { name: 'TURNED_FIELDS_PDF', bytes: TURNED_FIELDS_PDF },
    fixtures: MARKS,
    cases: WIDGET_ROTATION_CASES,
  },
  {
    file: 'anyone-fields.json',
    kind: 'forms.anyoneFields',
    fixture: { name: 'ANYONE_FIELDS_PDF', bytes: ANYONE_FIELDS_PDF },
    cases: ANYONE_FIELD_CASES,
  },
  {
    file: 'picture-buttons.json',
    kind: 'forms.pictureButtons',
    fixture: { name: 'PICTURE_BUTTON_PDF', bytes: PICTURE_BUTTON_PDF },
    fixtures: MARKS,
    cases: PICTURE_BUTTON_CASES,
  },
  {
    file: 'field-placeholder.json',
    kind: 'forms.placeholder',
    fixture: { name: 'FIELD_PLACEHOLDER_PDF', bytes: FIELD_PLACEHOLDER_PDF },
    // The signed page `crates/epdf-engine/tests/field_placeholder.rs` opens.
    fixtures: { signed: FIELD_PLACEHOLDER_SIGNED_PDF },
    cases: FIELD_PLACEHOLDER_CASES,
  },
  {
    file: 'field-locks.json',
    kind: 'forms.fieldLocks',
    fixture: { name: 'FIELD_LOCKS_PDF', bytes: FIELD_LOCKS_PDF },
    cases: FIELD_LOCK_CASES,
  },
  {
    file: 'image-fields.json',
    kind: 'forms.imageFields',
    fixture: { name: 'IMAGE_FIELD_PDF', bytes: IMAGE_FIELD_PDF },
    // The signed page and the blank one `crates/epdf-engine/tests/image_fields.rs` opens.
    fixtures: { signed: IMAGE_FIELD_SIGNED_PDF, blank: IMAGE_FIELD_BLANK_PDF },
    cases: IMAGE_FIELD_CASES,
  },
];

/** The group `recordFormPrediction` fills: its cases are the runner's tests. */
const FORM_PREDICTION_GROUP: Group = {
  file: 'form-prediction.json',
  kind: 'forms.prediction',
  fixture: { name: 'PREDICTION_FIXTURE_PDF', bytes: PREDICTION_FIXTURE_PDF },
  cases: [],
};

// --- Form repeat (#1190) ----------------------------------------------------

/** Whether `actual` has every member `shape` names, at any depth, as vitest's `toMatchObject` reads it. */
function matchesShape(actual: unknown, shape: unknown): boolean {
  if (Array.isArray(shape)) {
    return (
      Array.isArray(actual) &&
      actual.length === shape.length &&
      shape.every((entry, at) => matchesShape(actual[at], entry))
    );
  }
  if (shape !== null && typeof shape === 'object') {
    if (actual === null || typeof actual !== 'object') return false;
    return Object.entries(shape).every(([key, entry]) =>
      matchesShape((actual as Record<string, unknown>)[key], entry),
    );
  }
  return Object.is(actual, shape);
}

/**
 * What the runner reads of a saved file (`savedArrayOf`, `savedValuesListOf`
 * in `runFormRepeatConformance.ts`), for every object the file's text holds,
 * by its last version: an array object's refs and those of them the file has
 * no object for, and a dictionary's list of values (`/Opt`). A save's bytes
 * carry a fresh `/ID` and date each run; these don't.
 */
function savedFactsOf(bytes: Uint8Array): unknown {
  const text = new TextDecoder('latin1').decode(bytes);
  const present = new Set([...text.matchAll(/(\d+) 0 obj/g)].map((match) => Number(match[1])));
  const last = new Map<number, string>();
  for (const match of text.matchAll(/(?:^|\s)(\d+) 0 obj([\s\S]*?)endobj/g)) {
    last.set(Number(match[1]), match[2]!);
  }
  const arrays: Record<string, unknown> = {};
  const valuesLists: Record<string, string[]> = {};
  for (const [objectNumber, body] of [...last].sort(([a], [b]) => a - b)) {
    const array = /^\s*\[([^\]]*)\]/.exec(body);
    if (array) {
      const refs = [...array[1]!.matchAll(/(\d+) 0 R/g)].map((match) => Number(match[1]));
      arrays[objectNumber] = { refs, missing: refs.filter((ref) => !present.has(ref)) };
    }
    const list = /\/Opt\s*\[([^\]]*)\]/.exec(body);
    if (list) {
      valuesLists[objectNumber] = [
        ...list[1]!.matchAll(/\(((?:[^()\\]|\\.)*)\)|<([0-9A-Fa-f\s]*)>/g),
      ].map((entry) => entry[1] ?? entry[2]!);
    }
  }
  return { arrays, valuesLists };
}

/** `exchange` with a save's bytes as what the runner reads of them ({@link savedFactsOf}). */
function withSavedFacts(exchange: Exchange): Exchange {
  const answer = exchange.answer as { resolve?: { bytes?: { $hex?: string } } } | undefined;
  const saved = answer?.resolve?.bytes?.$hex;
  if ((exchange.request as { kind?: unknown }).kind !== 'document.saveBuffer' || saved === undefined) {
    return exchange;
  }
  const { size: _size, ...resolve } = answer!.resolve as Record<string, unknown>;
  return {
    ...exchange,
    answer: { resolve: { ...resolve, bytes: { $savedFacts: savedFactsOf(Buffer.from(saved, 'hex')) } } },
  };
}

/** The worker requests a session's close sends: the Rust runner's to do, as the open is. */
const CLOSE_KINDS = new Set(['close', 'document.close']);

/**
 * A runner that collects a suite's tests and its `beforeAll` and `afterAll`
 * to run here, with an `expect` of its own (`toBe`, `toEqual`,
 * `toMatchObject`, `toHaveLength`, `toContain`, `rejects.toMatchObject`) that
 * fails with `what` and the message.
 */
function collectingRunner(what: string): {
  runner: ConformanceTestRunner;
  tests: { name: string; body: () => void | Promise<void> }[];
  hooks: { before?: () => void | Promise<void>; after?: () => void | Promise<void> };
} {
  const tests: { name: string; body: () => void | Promise<void> }[] = [];
  const hooks: { before?: () => void | Promise<void>; after?: () => void | Promise<void> } = {};
  const fail = (message: string) => {
    throw new Error(`${what}: ${message}`);
  };
  const json = (value: unknown) => JSON.parse(JSON.stringify(value ?? null)) as unknown;
  const show = (value: unknown) => JSON.stringify(value);
  const matchers = (actual: unknown) => ({
    toBe: (expected: unknown) => {
      if (!Object.is(actual, expected)) fail(`${show(actual)} is not ${show(expected)}`);
    },
    toEqual: (expected: unknown) => {
      if (!isDeepStrictEqual(json(actual), json(expected))) {
        fail(`${show(actual)} does not equal ${show(expected)}`);
      }
    },
    toMatchObject: (shape: unknown) => {
      if (!matchesShape(json(actual), json(shape))) fail(`${show(actual)} does not match ${show(shape)}`);
    },
    toHaveLength: (length: number) => {
      if ((actual as { length?: unknown })?.length !== length) fail(`${show(actual)} has not length ${length}`);
    },
    toContain: (expected: unknown) => {
      if (!(actual as unknown[]).includes(expected)) fail(`${show(actual)} does not contain ${show(expected)}`);
    },
    rejects: {
      toMatchObject: async (shape: unknown) => {
        let error: unknown;
        try {
          await (actual as Promise<unknown>);
        } catch (caught) {
          error = caught;
        }
        if (error === undefined) fail('a call that should be refused resolved');
        if (!matchesShape({ code: (error as { code?: unknown }).code }, shape)) {
          fail(`${String(error)} does not match ${show(shape)}`);
        }
      },
    },
  });
  const runner: ConformanceTestRunner = {
    describe: (_name, body) => body(),
    test: (name, body) => void tests.push({ name, body }),
    beforeAll: (body) => void (hooks.before = body),
    afterAll: (body) => void (hooks.after = body),
    expect: matchers as unknown as ConformanceTestRunner['expect'],
  };
  return { runner, tests, hooks };
}

/**
 * `runFormRepeatConformance.ts`: every test run against the recording
 * engine, its own `expect`s checked here, and recorded as the worker saw it.
 * A test that opens several documents gives a case for each, named with its
 * place (`-1`, `-2`), its fixture carried as the case's `fixtureHex`. Each
 * exchange is a step of its own, so a change's step carries the events it
 * published (`changeEvents`), and a save answers what the runner reads of
 * the file ({@link savedFactsOf}). Op ids the client made up are fixed as in
 * `form-prediction.json`.
 */
async function recordFormRepeat(): Promise<unknown[]> {
  const { runner, tests, hooks } = collectingRunner('form repeat');
  let take: () => Exchange[] = () => [];
  const sessions: { fixture: Uint8Array; exchanges: Exchange[] }[] = [];
  const flush = () => {
    const taken = take();
    sessions.at(-1)?.exchanges.push(...taken);
  };
  runFormRepeatConformance(runner, {
    label: 'recorded',
    makeEngine: () => {
      const recording = recordingEngine();
      take = recording.take;
      // The main thread's engine, whose handles are the core's by another declaration.
      return recording.engine as unknown as Engine;
    },
    open: async (engine, pdf) => {
      flush();
      sessions.push({ fixture: pdf.slice(), exchanges: [] });
      const doc = await engine.open({ kind: 'bytes', id: 'form-repeat', bytes: pdf }, { scope: ['*'] });
      // The open is the Rust runner's to do.
      take();
      return doc;
    },
  });
  const cases: unknown[] = [];
  const names = new Set<string>();
  for (const test of tests) {
    await hooks.before!();
    take();
    sessions.length = 0;
    try {
      await test.body();
    } catch (error) {
      throw new Error(`form repeat: ${test.name}: ${error instanceof Error ? error.message : String(error)}`);
    }
    flush();
    for (const [at, session] of sessions.entries()) {
      const name = `${caseNameOf(test.name)}${sessions.length > 1 ? `-${at + 1}` : ''}`;
      if (names.has(name)) throw new Error(`form-repeat.json: duplicate case ${name}`);
      names.add(name);
      const exchanges = withFixedOpIds(
        session.exchanges
          .filter((exchange) => !CLOSE_KINDS.has(String((exchange.request as { kind?: unknown }).kind)))
          .map(withSavedFacts),
      );
      const steps = exchanges.map((exchange) => {
        const answer = exchange.answer as { resolve?: { result?: { items?: unknown } } } | undefined;
        const kind = (exchange.request as { kind?: unknown }).kind;
        const result = answer?.resolve?.result;
        const events =
          kind === 'document.apply' && result?.items
            ? { events: plain(changeEvents(result as unknown as ChangeResult)) }
            : {};
        return { exchanges: [exchange], ...events };
      });
      cases.push({ name, covers: test.name, fixtureHex: hex(session.fixture), steps });
    }
    await hooks.after!();
  }
  return cases;
}

/** The group `recordFormRepeat` fills: a case per session, each with its own fixture. */
const FORM_REPEAT_GROUP: Group = {
  file: 'form-repeat.json',
  kind: 'forms.repeat',
  fixture: { name: 'REPEAT_PAGES_PDF', bytes: REPEAT_PAGES_PDF },
  cases: [],
};

// --- Signing flow (#1187) ---------------------------------------------------

/** The fields a `forms.list` answers, by name, each with whether it holds a value ({@link fieldHoldsValue}). */
function holdsValueOf(answer: unknown): Record<string, boolean> | undefined {
  const fields = (answer as { resolve?: { snapshot?: { fields?: unknown } } } | undefined)?.resolve?.snapshot
    ?.fields;
  if (!Array.isArray(fields)) return undefined;
  return Object.fromEntries(
    (fields as FormField[]).map((each) => [each.name, fieldHoldsValue(fieldValueFactsOf(each))]),
  );
}

/**
 * An analysis without each step's object by object `changes`: those quote
 * the objects themselves, a widget's made-up `/NM`, the signing's `/M` and
 * the file's `/ID` among them, which are new every run. The verdicts and
 * findings stay.
 */
function withoutObjectChanges(answer: unknown): unknown {
  const analysis = (answer as { resolve?: { analysis?: { steps?: unknown[] } } } | undefined)?.resolve?.analysis;
  if (!analysis?.steps) return answer;
  const steps = analysis.steps.map((step) => {
    const { changes: _changes, ...rest } = step as Record<string, unknown>;
    return rest;
  });
  const resolve = (answer as { resolve: Record<string, unknown> }).resolve;
  return { ...(answer as object), resolve: { ...resolve, analysis: { ...analysis, steps } } };
}

/** A SHA-256 as hex: a file version the engine answers, new every run when the file is. */
const SHA256_HEX = /^[0-9a-f]{64}$/;

/**
 * `runSigningFlowConformance.ts`, recorded: every test run against the
 * recording engine with its own `expect`s checked, and the contract its
 * `beforeAll` builds as the first case. All of it is one engine with
 * several documents open, so each step names its document (`doc`), and a
 * step that opens one (`open`) carries the request the engine sent, its
 * scope and identity among it, and the engine's answer (`answer`): the
 * document's security and the protection its signatures put on it, which
 * every later request's authority carries, with the moment the security
 * was probed (a clock reading) as `"<probed>"`.
 *
 * A signed file is new bytes every run (the signing time, the digest, the
 * file's `/ID`), and the suite opens what an earlier step answered. So
 * bytes an answer carries are recorded as a name (`{ "$bytes": "b3" }`),
 * and an open of those bytes names them; the Rust runner opens what its own
 * engine answered under that name. Bytes no answer carried (the suite's
 * blank page) are the open's `$hex`. For the same reason a file version's
 * SHA-256 is a name (`"<sha:2>"`), and so is a signing's id, which the
 * engine makes up (`"pred-op-2"`, as `withFixedOpIds` names it): the Rust
 * runner takes the value its engine answered where the name first appears,
 * holds every later answer to it, and sends it where a request names it.
 * An analysis is recorded without its steps' object by object `changes`
 * ({@link withoutObjectChanges}).
 *
 * A form's appearance is recorded as what the suite reads of its pixels:
 * its size, the largest alpha, and the earlier raster of the same widget it
 * is pixel for pixel (`same`, numbered in the case's order), not the
 * pixels, which two builds of the rasterizer may draw a bit apart
 * (`crates/epdf-engine/tests/annotation_appearance.rs`). A `forms.list`
 * records, by field, what `fieldHoldsValue(fieldValueFactsOf(field))` says
 * of the field as it was read (`holdsValue`).
 */
async function recordSigningFlow(): Promise<unknown[]> {
  const { runner, tests, hooks } = collectingRunner('signing flow');
  let take: () => Exchange[] = () => [];
  /** Bytes an answer carried, by hex, under the name the vector gives them. */
  const named = new Map<string, string>();
  /** Each recorded document by the `docId` the engine gave it. */
  const docs = new Map<unknown, string>();
  let steps: unknown[] = [];
  let rasters: { key: string; hex: string }[] = [];
  let opened = 0;

  const docOf = (exchange: Exchange) => {
    const id = docIdOf.get(exchange);
    const doc = docs.get(id);
    if (doc === undefined) throw new Error(`signing flow: a request for a document never opened (${String(id)})`);
    return doc;
  };

  /** `answer` with each appearance's pixels as what the suite reads of them, and its bytes named. */
  const recordedAnswer = (answer: unknown): unknown => {
    const walk = (value: unknown): unknown => {
      if (Array.isArray(value)) return value.map(walk);
      if (value === null || typeof value !== 'object') return value;
      const record = value as Record<string, unknown>;
      const raster = record.raster as
        | { width: number; height: number; stride: number; data?: { $hex?: string } }
        | undefined;
      if (raster?.data?.$hex !== undefined) {
        const bytes = Buffer.from(raster.data.$hex, 'hex');
        const rows: Buffer[] = [];
        for (let y = 0; y < raster.height; y++) {
          rows.push(bytes.subarray(y * raster.stride, y * raster.stride + raster.width * 4));
        }
        const pixels = Buffer.concat(rows);
        let maxAlpha = 0;
        for (let at = 3; at < pixels.length; at += 4) maxAlpha = Math.max(maxAlpha, pixels[at]!);
        const key = JSON.stringify([record.ref, record.mode]);
        const hex = pixels.toString('hex');
        const same = rasters.findIndex((each) => each.key === key && each.hex === hex);
        rasters.push({ key, hex });
        const { data: _data, stride: _stride, ...rest } = raster;
        return {
          ...Object.fromEntries(Object.entries(record).map(([k, v]) => [k, k === 'raster' ? undefined : walk(v)])),
          raster: { ...rest, $raster: { maxAlpha, same: same < 0 ? null : same } },
        };
      }
      if (Object.keys(record).length === 1 && typeof record.$hex === 'string') {
        let name = named.get(record.$hex);
        if (name === undefined) {
          name = `b${named.size + 1}`;
          named.set(record.$hex, name);
        }
        return { $bytes: name };
      }
      return Object.fromEntries(Object.entries(record).map(([key, entry]) => [key, walk(entry)]));
    };
    return walk(answer);
  };

  const flush = () => {
    for (const exchange of take()) {
      const kind = (exchange.request as { kind?: unknown }).kind;
      const analysis = kind === 'signatures.analyze';
      const answer = recordedAnswer(analysis ? withoutObjectChanges(exchange.answer) : exchange.answer);
      let recorded: Exchange = { ...exchange, answer };
      if (analysis) {
        // The made-up names it counted were in the changes left out.
        if (JSON.stringify(answer).includes('"<uuid>"')) {
          throw new Error('signing flow: an analysis names a made-up name outside its changes');
        }
        const { uuids: _uuids, ...rest } = recorded;
        recorded = rest;
      }
      const result = (answer as { resolve?: { result?: { items?: unknown } } } | undefined)?.resolve?.result;
      const events =
        kind === 'document.apply' && result?.items
          ? { events: plain(changeEvents(result as unknown as ChangeResult)) }
          : {};
      const holds = kind === 'forms.list' ? holdsValueOf(exchange.answer) : undefined;
      steps.push({
        doc: docOf(exchange),
        exchanges: [recorded],
        ...events,
        ...(holds ? { holdsValue: holds } : {}),
      });
    }
  };

  runSigningFlowConformance(runner, {
    label: 'recorded',
    makeEngine: () => {
      const recording = recordingEngine();
      take = recording.take;
      // The main thread's engine, whose handles are the core's by another declaration.
      return recording.engine as unknown as Engine;
    },
    open: async (engine, scope, identity, bytes) => {
      flush();
      const doc = `d${++opened}`;
      const handle = await engine.open(
        { kind: 'bytes', id: `signing-flow-${opened}`, bytes: bytes.slice() },
        { scope: [...scope], identity },
      );
      const [first, ...rest] = take();
      if (!first) throw new Error('signing flow: an open sent nothing');
      docs.set(docIdOf.get(first), doc);
      const walk = (value: unknown): unknown => {
        if (Array.isArray(value)) return value.map(walk);
        if (value === null || typeof value !== 'object') return value;
        const record = value as Record<string, unknown>;
        if (Object.keys(record).length === 1 && typeof record.$hex === 'string') {
          const name = named.get(record.$hex);
          return name === undefined ? record : { $bytes: name };
        }
        return Object.fromEntries(Object.entries(record).map(([key, entry]) => [key, walk(entry)]));
      };
      const answer = JSON.parse(JSON.stringify(first.answer ?? null), (key, value: unknown) =>
        key === 'securityProbedAt' && typeof value === 'number' ? '<probed>' : value,
      ) as unknown;
      steps.push({ doc, open: walk(first.request), answer });
      for (const exchange of rest) {
        steps.push({ doc: docOf(exchange), exchanges: [{ ...exchange, answer: recordedAnswer(exchange.answer) }] });
      }
      return handle as unknown as Awaited<ReturnType<SigningFlowConformanceOptions['open']>>;
    },
  });

  const cases: unknown[] = [];
  const run = async (name: string, covers: string, body: () => void | Promise<void>) => {
    steps = [];
    rasters = [];
    try {
      await body();
    } catch (error) {
      throw new Error(`signing flow: ${covers}: ${error instanceof Error ? error.message : String(error)}`);
    }
    flush();
    cases.push({ name, covers, steps: withNamedDigests(withFixedOpIds(steps as Exchange[])) });
  };
  /** A SHA-256 the engine answered, by the name the vector gives it. */
  const digests = new Map<string, string>();
  const withNamedDigests = (value: unknown, key?: string): unknown => {
    if (typeof value === 'string' && key !== '$hex' && SHA256_HEX.test(value)) {
      if (!digests.has(value)) digests.set(value, `<sha:${digests.size + 1}>`);
      return digests.get(value);
    }
    if (Array.isArray(value)) return value.map((entry) => withNamedDigests(entry));
    if (value === null || typeof value !== 'object') return value;
    return Object.fromEntries(Object.entries(value).map(([k, entry]) => [k, withNamedDigests(entry, k)]));
  };
  await run('the-contract', "The runner's beforeAll: the sender places each signer's fields.", hooks.before!);
  const names = new Set<string>();
  for (const test of tests) {
    const name = caseNameOf(test.name);
    if (names.has(name)) throw new Error(`signing-flow.json: duplicate case ${name}`);
    names.add(name);
    await run(name, test.name, test.body);
  }
  await hooks.after!();
  return cases;
}

/** The group `recordSigningFlow` fills: one engine, the cases in order, each opening what it needs. */
const SIGNING_FLOW_GROUP: Group = {
  file: 'signing-flow.json',
  kind: 'signatures.signingFlow',
  fixture: '(each open names its bytes)',
  cases: [],
};

// --- Change kinds -----------------------------------------------------------

/** The sides `changeKindsUnknownTo` is asked about: none said, older, this one, newer. */
const VERSIONS = [null, '2.9', '3.0', '3.1', '3.2', '3.3', '3.4', '3.5', '4.0'] as const;

function kindsVector(): unknown {
  const kinds = [...CHANGE_KINDS];
  const asked = [...kinds, 'pages.someKindFromANewerServer'];
  return {
    schemaVersion: SCHEMA_VERSION,
    kind: 'wire.changeKinds',
    apiVersion: API_VERSION,
    // The version the validation-data routes and a prepare with no field arrived in (4cb85c91e).
    validationInfoSince: VALIDATION_INFO_SINCE,
    // A signature mark as an image, or none, and a field's purpose and format (fcb69611f, 833b40015).
    markImageOrNoneSince: MARK_IMAGE_OR_NONE_SINCE,
    fieldPurposeAndFormatSince: FIELD_PURPOSE_AND_FORMAT_SINCE,
    // A field's assignment, anyone among them, and its placeholder (#1166, #1173).
    fieldAssignmentSince: FIELD_ASSIGNMENT_SINCE,
    fieldPlaceholderSince: FIELD_PLACEHOLDER_SINCE,
    // A push button's image and a widget's layout (7d5691a5a).
    buttonImageAndLayoutSince: BUTTON_IMAGE_AND_LAYOUT_SINCE,
    since: Object.fromEntries(kinds.map((kind) => [kind, changeKindSince(kind as ChangeKind)])),
    rows: CHANGE_KIND_SINCE,
    asked,
    unknownTo: VERSIONS.map((version) => ({
      version,
      unknown: changeKindsUnknownTo(version, asked),
    })),
    lacks: VERSIONS.flatMap((version) =>
      [null, '3.0', '3.1', '3.2', '3.3', '3.4'].map((since) => ({
        version,
        since,
        lacks: lacksWhatArrivedIn(version, since),
      })),
    ),
  };
}

// --- Output -----------------------------------------------------------------

function serialize(group: Group, cases: readonly unknown[]): string {
  const fixture =
    typeof group.fixture === 'string'
      ? { fixture: group.fixture }
      : { fixture: group.fixture.name, fixtureHex: hex(group.fixture.bytes) };
  const fixtures = group.fixtures
    ? { fixtures: Object.fromEntries(Object.entries(group.fixtures).map(([k, v]) => [k, hex(v)])) }
    : {};
  const head = JSON.stringify(
    { schemaVersion: SCHEMA_VERSION, kind: group.kind, ...fixture, ...fixtures },
    null,
    2,
  ).replace(/\n}$/, ',');
  const body = cases.map((entry) => `  ${JSON.stringify(entry)}`).join(',\n');
  return `${head}\n  "cases": [\n${body}\n  ]\n}\n`;
}

async function emit(relative: string, text: string, check: boolean): Promise<boolean> {
  const absolute = join(vectorsRoot, relative);
  let current: string | undefined;
  try {
    current = await readFile(absolute, 'utf8');
  } catch {
    current = undefined;
  }
  if (current === text) {
    process.stdout.write(`  ok      changes/${relative}\n`);
    return false;
  }
  if (check) {
    process.stdout.write(`  DIFFERS changes/${relative}${current === undefined ? ' (missing)' : ''}\n`);
    return true;
  }
  await mkdir(dirname(absolute), { recursive: true });
  await writeFile(absolute, text);
  process.stdout.write(`  written changes/${relative}\n`);
  return false;
}

async function main(): Promise<void> {
  const check = process.argv.includes('--check');
  let differs = false;
  for (const group of [...GROUPS, ...CATCHUP_GROUPS]) {
    const names = new Set<string>();
    for (const entry of group.cases) {
      if (names.has(entry.name)) throw new Error(`${group.file}: duplicate case ${entry.name}`);
      names.add(entry.name);
    }
    const cases: unknown[] = [];
    for (const entry of group.cases) cases.push(await runCase(group, entry));
    differs = (await emit(group.file, serialize(group, cases), check)) || differs;
  }
  differs =
    (await emit(FORM_PREDICTION_GROUP.file, serialize(FORM_PREDICTION_GROUP, await recordFormPrediction()), check)) ||
    differs;
  differs =
    (await emit(FORM_REPEAT_GROUP.file, serialize(FORM_REPEAT_GROUP, await recordFormRepeat()), check)) ||
    differs;
  differs =
    (await emit(SIGNING_FLOW_GROUP.file, serialize(SIGNING_FLOW_GROUP, await recordSigningFlow()), check)) ||
    differs;
  differs = (await emit('kinds.json', `${JSON.stringify(kindsVector(), null, 2)}\n`, check)) || differs;
  if (differs) {
    process.stderr.write(
      '\nChange vectors differ. Regenerate with:\n' +
        '  pnpm --filter @embedpdf/tooling-engine-conformance run changes\n' +
        'and commit the diff.\n',
    );
    process.exitCode = 1;
  }
}

main().catch((error: unknown) => {
  process.stderr.write(
    `generate-change-vectors: ${error instanceof Error ? (error.stack ?? error.message) : String(error)}\n`,
  );
  process.exitCode = 1;
});
