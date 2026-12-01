# CU-C3: vectors and the work order

The engine vectors and the plugin vectors were each regenerated twice, byte-identical both times,
after three plugin generator files were brought in line with upstream (CU-C3-D1). All 36 engine
`:check` scripts and all 4 plugin checks pass again. `cargo test --workspace` goes from 3,773
passed and 0 failed at `486f1a7b1` to 3,751 passed and 22 failed: 11 in `epdf-engine`, 11 in 4
plugin crates. No Rust changed. The engine failures are `hasValuesList` on checkbox and radio rows,
the new `forms.repeat` kind, and #1190's undo of an added widget; the plugin failures are #1186's
press point and handle layout, #1189's stamp preview, and #1187's fill through `doc.apply`. Nothing
new upstream has a Rust pass yet: 17 `runFormRepeatConformance` tests, 8
`runSigningFlowConformance` tests, the `forms.repeat` change round trip, and 342 plugin lines no
vector runs. H3's guards survive #1186 (CU-C2 report, "H3"). The work order is the last section.
Decisions are in [`../decisions/CU-C3.md`](../decisions/CU-C3.md).

## Commits

| Commit | Summary |
|---|---|
| `bd824d12e` | Plugin generators follow upstream: `repeat` in the fake forms service, `hasValuesList` on checkbox and radio fixtures, signature fills answered through `apply` (CU-C3-D1) |
| `c567904aa` | Engine vectors regenerated: 11 files |
| `2b294fe91` | Plugin vectors regenerated: 18 files |
| `e5758ffbe` | `vectors/coverage.json` regenerated |
| the commit that adds this file | CU-C2 and CU-C3 records, results and scripts |

Made in container `embed-pdf-catchup1201`, worktree `/workspaces/wt/CU-C2`, after `486f1a7b1`.

## Engine vectors

`regen2x.sh` ran every engine generator group twice: identical logs, identical sha256 lists over
74 files (`regen1/engregen-run{1,2}.sha`, both `a42ba2a9`), every group `ok`. No generator needed a
change, and no vector gained an error string (`eng-errgrep.log`). 11 files changed:

| Files | Change | Upstream |
|---|---|---|
| `forms/{snapshot,write,field,apply}`, `changes/{field-placeholder,field-purpose-format,form-copy,form-prediction}` | checkbox and radio rows gain `hasValuesList: false` (1, 3, 3, 2, 1, 1, 6 and 21 cases) | #1190, runtime#139 (`readFormSnapshot.ts`, `EPDFForm_HasFieldValuesList`) |
| `changes/kinds` | `apiVersion` `3.4` to `3.5`; `forms.repeat` since `3.5`, a verb and asked | #1190 (`wire/changeKinds.ts`, `engine/formVerbs.ts`) |
| `changes/image-fields` | `it-is-one-change-an-undo-takes-the-script-off-again`: the undone `forms.addWidget` reports `changedWidgets` and `redrawnWidgets` `[7, 96, 94]` where it reported `[7]` | #1190 `addedWidgetsBack` (CU-C3-D2) |
| `changes/picture-buttons` | `undoing-the-added-place`: the undone widget is 93 where it was 87, `widgets` is empty, and the case makes up no name | #1190 `addedWidgetsBack` (CU-C3-D2) |

`wire/requests.json` did not change: no wire case sends a repeat.

## Plugin vectors

`TZ=UTC pnpm run vectors` twice: identical sha256 lists over 129 files, `prelude.js` included
(`regen1/plugregen-run{1,2}.sha`, both `408583b7`). 18 vector files changed, the 18 that
`vectors:check` named once the generator ran past the signature suite (`vectors-check-pre.log`).
`prelude.js` did not change. No error strings (`plug-errgrep.log`).
`pnpm run coverage` twice gave the same `coverage.json` (sha256 `93358d99`), and `coverage:check`
passes.

| Vector files | Cases changed | Change | Upstream |
|---|---|---|---|
| `core/acrojs`, `plugins/form-{actions,core,design,fill,groups,purposes,scripting}` | 1, 13, 51, 5, 27, 2, 2, 4 | engine field rows as in the engine vectors | #1190 |
| `core/annotation-kinds` | 21 of 112 | a box family gains `handleLayout` | #1186 (`shapes/family.ts`, `box.ts`, `text-box.ts`) |
| `core/annotation-hit` | 1 of 17 | `hitCalls/page`: an edge press on a small box is handle `w`, `ew-resize`, where it was `nw` | #1186 (`hit.ts`, `rect.ts`) |
| `core/annotation-{update,measurement-model,view}`, `plugins/annotation-{api,reconciliation}` | 8, 3, 2, 1, 4 | handle and group drafts gain the press point `start` | #1186 (`update/edit.ts`) |
| `plugins/annotation-tools` | 5 of 39 | `preview` on armed stamp reads; `draft.start`; a handle's place on an offset crop | #1189, #1186 |
| `plugins/stamp-placement` | 1 of 22 | `preview` on the ghost read | #1189 (`write/stamps.ts`) |
| `plugins/signature` | 48 of 48 | every document's default answer is now an `apply` answer; 4 cases trace `apply` with a `forms.setSignatureAppearance` op where they traced the direct call; `place-by-mode-visual` records 3 state changes, the first in `annotation::a` | #1187 (`write/fill.ts`), CU-C3-D1 |

## Tests

All in the container, `CARGO_TARGET_DIR=/workspaces/target`.

| Check | Merge (`486f1a7b1`) | Now (`e5758ffbe`) |
|---|---|---|
| `cargo test --workspace --no-fail-fast` | 3,773 passed, 0 failed, 2 ignored | 3,751 passed, 22 failed, 2 ignored |
| engine `:check` scripts | 31 of 36 | 36 of 36 (`engconf.all` hashes `27a10bbd`, as at `8981b9b5d`) |
| plugin `vectors:check`, `coverage:check`, `test:harness`, `typecheck` | 1 of 4 | 4 of 4 |
| plugin `replay:check` | not run | fails: 48 cases in 9 vector files |
| plugin evidence tests | 771 passed, 2 failed at `8981b9b5d` | 762 passed, 11 failed (CU-C3-D3) |
| TS `turbo run test` over `packages/**` | CU-C2's numbers | not rerun: no file under `packages/` changed |

Every failing test with its first difference, cause, PR and job is in
[`../results/CU-C3-cargo-failures.md`](../results/CU-C3-cargo-failures.md). By crate:
`epdf-engine` 11 (`change_ops` 7, `form_apply`, `form_field`, `form_reader`, `form_write` 1 each),
`epdf-annotation-core` 4, `epdf-plugin-annotation` 3, `epdf-plugin-signature` 3,
`epdf-plugin-stamp` 1. The `replay:check` cases: `core/annotation-kinds` 21, `core/annotation-update`
8, `plugins/annotation-tools` 5, `plugins/signature` 5, `plugins/annotation-reconciliation` 4,
`core/annotation-measurement-model` 2, and 1 each in `core/annotation-hit`, `plugins/annotation-api`
and `plugins/stamp-placement`. `epdf-plugin-form` fails nothing, because it passes engine rows
through as JSON; that says nothing about #1190's and #1187's form calls, which no vector makes.

The 2 evidence failures at `8981b9b5d` are the known ones. The 9 added after the regeneration are
archive checks in 7 files: `form-current.test.ts`, `form-live.test.ts`, `form-script.test.ts`,
`link-current.test.ts`, `remaining-current.test.ts` and `stamp-mutations.test.ts` 1 each,
`stamp-placement.test.ts` 3. They wait for CU-C6's re-pin (CU-C3-D3).

## Runner tests without a Rust pass

`scripts/cu-c3/runner-tests.py` over `packages/engine/core/src/conformance/run*.ts`,
`2011f746d..7b7201308`: two new runners, no test added, changed or removed in any other.
`runChangeConformance.ts` (47 tests, none changed) gains one entry in `ROUND_TRIPS`: `forms.repeat`,
the name field repeated on an empty page, merged with its widget so the new widget splits it
(`runChangeConformance.ts:387`). No Rust test or vector names either runner, `forms.repeat`,
`hasValuesList` or `fieldHoldsValue`'s facts.

`runFormRepeatConformance.ts`, 17 tests, all added, none with a Rust pass (CU-C4):

1. a field with a value gets one more widget on every page, as one op, one event and one undo
2. an image field becomes a field on each page, moved where its page is shown turned
3. `as` says what a page gets, whatever the field holds
4. what is repeated is what the first page shows, kept on a smaller page
5. a checkbox and a radio show one value on every page
6. one undo takes the widgets off every page, however the file keeps a page's annotations
7. a field stored as one object with its widget is split, and one undo puts it back on its page
8. an undo takes the new widgets out of the field's own list, wherever the file keeps it
9. an undo leaves a field whose own list of widgets changed since
10. an undo puts a split field back where its widget stands now
11. a group whose values a list names repeats with its values
12. a group whose values a list names undoes and redoes with its values
13. a group whose list repeats its on-state names still names its values in a list
14. a checkbox and a group of one button whose list names Yes get an entry per widget
15. an undo leaves what someone changed since
16. a redo leaves out a field whose name another field now sits under
17. a call that is refused writes nothing

`runSigningFlowConformance.ts`, 8 tests, all added, none with a Rust pass (CU-C5):

1. a mark drawn in seals nothing, and is replaced or taken out before the signing
2. a signing with no appearance keeps the mark the field shows
3. a field that holds no mark is signed with nothing to show
4. the day written before the signing is in the signed revision, and the signer's fields are locked
5. a prepared signing: the form reads as it will be sealed, and takes no change until it is cancelled
6. what holds a value, kind by kind, is what a signing with no lock locks
7. a radio group whose chosen button exports nothing in the file holds a value
8. the next signer finishes the same way, and the first signature still holds

The signing-flow runner calls only engine verbs the Rust engine has: `signatures.prepare`,
`complete`, `cancel`, `list`, `analyze`, `downloadRevision`, `forms.setValue`,
`setSignatureAppearance`, `list`, `get`. Much of it may pass once it has a vector; nothing has
checked that.

Change-conformance cases without a Rust pass after the regeneration: the `forms.repeat` round trip
above (no vector yet), and the 31 regenerated cases the Rust replay fails, `changes/form-prediction`
21, `changes/form-copy` 6 (`copy-a-text-field`, `copy-a-radio-group`, `copy-one-widget-of-a-group`,
`the-copies-take-the-numbers-given`, `copies-on-another-page`, `an-undo-takes-the-copies-away`), and
1 each in `changes/field-placeholder` (`a-create-names-a-placeholder-on-every-kind`),
`changes/field-purpose-format` (`a-create-names-a-purpose-on-every-kind`), `changes/image-fields`
(`it-is-one-change-an-undo-takes-the-script-off-again`) and `changes/picture-buttons`
(`undoing-the-added-place`), plus `changes/kinds.json`.

## Coverage gaps

`scripts/cu-c3/gaps.py` (range `2011f746d..7b7201308`): 342 uncovered statement lines upstream
added, in 14 files (`/workspaces/logs/CU-C3/coverage-gaps.txt`, `e83b91b9`).

| Package | Lines | Where |
|---|---|---|
| `plugin/signature` | 194 | `write/finish.ts` 179 (all of `finish()`), `write/sign.ts` 10 (lines 139-144, 187-190), `write/fill.ts` 4 (55-58, the cancelled fill), `read/signatures.ts` 1 (67, `canFinish`) |
| `plugin/form` | 138 | `write/typing.ts` 54 (drafts committed before a signing), `write/fields.ts` 49 (347-399, `repeat`), `write/prefill.ts` 19 (61-79, `setSigningDate`), `read/value-checks.ts` 14 (175-188, `validateConfirmed`), `sync/predict.ts` 2 (163, 477) |
| `core/annotation` | 5 | `hit.ts:420`, `shapes/index.ts:59`, `view.ts:729`, `:757`, `:888` |
| `plugin/annotation` | 5 | `tools/ghost.ts:252`, `write/stamps.ts:219-222` |

`core/annotation/src/shapes/family.ts` and `types.ts` are touched upstream and never loaded under
coverage. The eight i18n string files match their TypeScript (`i18n-strings.sh`: 74 keys each,
none missing, extra or changed); upstream changed only `packages/plugin/i18n/package.json`.

## Work order

CU-C4 and CU-C5 run in sequence on this branch; CU-C6 follows on the same branch; CU-C7 branches
from CU-C6's tip, CU-C8 from CU-C7's. TS sources named are under
`packages/engine/{core,services}/src/` unless the path says otherwise; Rust under
`crates/epdf-engine/src/` unless it says otherwise.

### CU-C4: `forms.repeat` (#1190, #1191, runtime#139)

Failing now, to fix: all 11 `epdf-engine` tests. Done when they pass and the 17 form-repeat tests
and the `forms.repeat` round trip have Rust passes.

1. The op and its result. `Change.ts`: the op `forms.repeat` (`field`, `pages: 'all' | PageRef[]`,
   `as?: 'boxes' | 'fields'`, `objectNumbers?`) and its item, `FormRepeatResult` (`as`, `fields`,
   `widgets`, `dropped`, `calculationOrder?`, `meta`) with `undone?`. `wire/changeSchemas.ts`,
   `wire/schemas.ts` (`FormRepeatAsSchema`, `FormRepeatResultSchema`), `validation.ts`. In Rust
   `features/changes/{op,item,applier,record}.rs` (`ChangeApplier.ts` +9, `ChangeRecord.ts` +106).
2. `features/changes/kinds.rs`: `forms.repeat` since `3.5`, a verb and asked, and `apiVersion`
   `3.5`; fixes `every_change_kind_has_the_version_it_arrived_in`.
3. The plan, before any write: `transfer/formRepeat.ts` (451 lines: `planFormRepeats`,
   `formRepeatRefusalOf`, `formRepeatDefaultOf`, `formRepeatPlaceOf`, `formRepeatScopeOf`,
   `FormRepeatLimits`) and `transfer/planFormRepeat.ts` (each create checked as a copy's is,
   `checkedFieldDraft`), beside `features/transfer/plan_form.rs`. Refusals: `NotFound` for a field
   or page the document lacks, `InvalidArg` for a signature field or a field on no page, and an
   invalid field for its kind. Rights: `doc.forms.modify`, `doc.forms.script` to keep scripts,
   submits and links.
4. The write: `features/forms/FormRepeater.ts` (203 lines) and `FormMutator.ts` (+300: `addWidgets`
   with values, `authorWidget.ts`, `createPlannedFields.ts`) into `features/forms/{field,write}.rs`
   and a new module for the repeater. Both modes: as boxes, one more widget per page, a radio group
   gets `radiosInUnison`, a page the field already shows on is left alone; as fields, a field per
   page named as a copy is, with no value. A field stored as one object with its widget splits.
   The add-widget caller at `features/forms/field.rs:1717` passes the toggle's value to
   `attach_widget` (CU-C2-D2) for a group whose values `/Opt` names (`FormMutator.ts:1201`).
5. `hasValuesList` on checkbox and radio rows: `readFormSnapshot.ts:232`, `:244`,
   `forms/field.ts`, `forms/schema.ts`, `forms/valuesList.ts` (`withValuesList` for an older
   answer). Add `Document::has_field_values_list` to `crates/pdfium/src/form_write.rs` (CU-C2-D3),
   read it in `features/forms/snapshot.rs`. `forms/widgets.ts` (`addedToggleStates`,
   `addedWidgetChecked`) into `features/forms/widgets.rs`. This alone fixes 9 of the 11 tests.
6. Exact undo and redo: `changes/internal/formChanges.ts` (+663), `addedWidgetsBack` (`:447`)
   among it: the new widgets leave the field's own list wherever the file keeps it, a split field
   goes back where its widget stands now, a field whose list changed since is left, a redo leaves
   out a field whose name another now sits under, and the value goes back into `/Opt`
   (`formChanges.ts:568`, `attach_widget` with `Some`). In `features/changes/{fields,forms}.rs`.
   Fixes `a_push_button_takes_an_image` and `a_push_button_holds_a_picture` (CU-C3-D2). The plan's
   named risk is here: upstream fixed this undo three times inside #1190.
7. Events: `events/changeEvents.ts` (+25): as boxes one `forms.widgetAdded` (or, undone,
   `forms.widgetRemoved`) for the field; as fields one `forms.created` (undone, `forms.deleted`) per
   field, sharing `origin.tx`; none when no page got anything. In `host.rs`. Also
   `services/src/worker-host/pageSpaceBoundary.ts` (+3) into `page_space/boundary.rs`.
8. Vectors: a `forms.repeat` group in `tooling/engine-conformance/src/generate-change-vectors.ts`
   running `runFormRepeatConformance.ts`'s 17 tests one session each, as the field-locks and
   image-field groups do, and a Rust test file (`crates/epdf-engine/tests/form_repeat.rs`, or cases
   in `change_ops.rs`); regenerate, which moves the plugin vectors again.

### CU-C5: signing finish, engine half (#1187)

Nothing fails now for this. Done when the 8 signing-flow tests pass in Rust and the 27b signature
vectors still pass.

1. Field value facts: `forms/holdsValue.ts` (`FieldValueFacts`, `fieldHoldsValue`,
   `fieldValueFactsOf`, exported from `@embedpdf/engine-core`), `readFieldValueFacts` in
   `readFormSnapshot.ts`, used by `forms/internal/fieldGroups.ts`. Rust has `field_holds_value` on a
   whole field read (`features/signature/mutator.rs:485`, with a perf note at `:467`); make the
   facts a public helper the signature plugin can call, since `finish()` decides what is missing
   with them.
2. `packages/core/signature/src/sign.ts`: `afterPrepare` on `SignInput`, called after the prepare
   and before the key signs; a rejection cancels the candidate and `sign()` rejects with it. In
   `crates/plugins/signature-core/src/sign.rs` (`sign`, `sign_with`, `complete_prepared`).
3. A generator group for `runSigningFlowConformance.ts` (the runner uses only verbs Rust has, see
   above) and a Rust test file beside `crates/epdf-engine/tests/signature_sign.rs`.

### CU-C6: plugin crates (#1187, #1190, #1186, #1189)

Failing now, to fix: the 11 plugin tests in 4 crates. Done when `replay:check` passes, the 342
uncovered lines have generator cases, and the evidence archives are re-pinned (CU-C3-D3).

1. `epdf-annotation-core` (`crates/plugins/annotation-core`, #1186): `handleLayout` on box
   families (`shapes/{family,box,text-box,index}.ts` into `src/shapes/`), small boxes' corner
   handles outside and a move by the inside (`hit.ts` +250 into `hit.rs`, `rect.ts` +88 into
   `rect.rs`: `rectCornerPoints`, `rectHandlePoint`, `unionRect`, `RectHandle`), the press point
   `start` on handle and group drafts and `pointAfterTravel` (`update/edit.ts` into `src/update/`),
   `geometry.ts`, `view.ts` (+49), `types.ts` (+41). 4 tests, 32 cases.
2. `epdf-plugin-annotation` (`crates/plugins/annotation`): #1186's `read/chrome.ts` (handle size by
   the effective scale) into `src/read/chrome.rs`; #1189's armed stamp read once with its preview
   bytes (`write/stamps.ts` +131: `readStampSource`, `readToolStamp`, `clickStamp`, an owned copy of
   the preview) into `src/write/stamps.rs`, the ghost (`tools/ghost.ts`) into `src/tools/ghost.rs`,
   and `preview: StampPreviewProvider | null` on the contract (`contract.ts`, `host-contract.ts`).
   3 tests, 10 cases; most clear with item 1.
3. `epdf-plugin-stamp` (`crates/plugins/stamp`): the `preview` a ghost read returns. 1 test.
4. `epdf-plugin-signature` (`crates/plugins/signature`, #1187, D-2): a fill or clear is one change
   through `ctx.changes.stage` with the op `forms.setSignatureAppearance` and the labels
   `signature.fillField` and `signature.clearField`, and a fill cancelled while its mark was read
   stages nothing (`write/fill.ts`); `finish()` and `canFinish()` (`write/finish.ts`, 366 lines:
   `SignatureFinishOptions`, `SignatureFinishResult` `signed` or `incomplete` with `missing` and
   `invalid`), the `finish` mode, `mark` optional on `SignFieldInput` and
   `PrepareSignatureInput`; drafts written before `sign()` and `prepareSignature()`, refused typing
   kept (`write/sign.ts` +116: `writeTyping`, `requireTypingWritten`, `seal`); `busy` counted
   across overlapping signings (`services/store.ts`); the form plugin's host lens for the signing
   day (`services/siblings.ts`); `listOwnUnsigned` (`read/signatures.ts`). 3 tests now; then
   `finish.test.ts` (22) and `finish.integration.test.ts` (42) as generator cases. Give
   `the-sign-here-target` its own answer for Sig4 (CU-C3-D1).
5. `epdf-plugin-form` (`crates/plugins/form`): `repeat(ref, { pages: 'all' | (PageRef | number)[],
   as? })` resolving `{ fields, widgets, dropped }` and `canRepeat(ref)` (#1190, `contract.ts`,
   `write/fields.ts` +72, `model.ts` `withoutGoneWidgets`, `sync/predict.ts` +6); the host lens
   `commitDraftTexts()`, `setSigningDate()` and `validateConfirmed()` (#1187, `host-contract.ts`,
   `write/typing.ts` +156, `write/prefill.ts`, `read/value-checks.ts`). `canRepeat` and `repeat`
   are called by `packages/viewer/chrome/src/ui/form-design-panel.tsx`, the repeat sidebar.
6. Harness members `core-wasm` reaches (`scripts/cu-c3/capability-gaps.py`): form `repeat`,
   `canRepeat`, `commitDraftTexts`, `setSigningDate`, `validateConfirmed`; signature `finish`
   (called by the annotation menus in `packages/framework/{react,angular,svelte,vue}`) and
   `canFinish`. Every other plugin's list is unchanged by this range.
7. #1188 (focus ring on push buttons, image and signature fields; a cursor in every box of a
   pressed control) is framework code only (`packages/framework/*`); check it in the Rust viewer.
8. Generator cases for the 342 uncovered lines, then the evidence re-pin.

### CU-C7 and CU-C8: what each wrapper exposes (D-1, D-2)

Kotlin (`platforms/android`), .NET (`platforms/dotnet`) and Swift (`platforms/apple`) reach forms
and signing through the plugins' UniFFI records (`crates/plugins/form/src/ffi.rs`,
`ffi/editing.rs`, `crates/plugins/signature/src/ffi/`), built by `epdf-uniffi`; the browser through
`epdf-web` and `packages/core-wasm`, which reach a plugin through its harness members and pass rows
as JSON. `epdf-capi` has no form or signing call, so .NET's D-1 half goes through UniFFI
(CU-C3-D5).

| Surface | Change | Who | Behaviour owner |
|---|---|---|---|
| `FormFieldDetail::Checkbox`, `::Radio` (`crates/plugins/form/src/ffi.rs:202`, `:206`) | add `has_values_list: bool` | all four | CU-C4 5 |
| `FormHandle` | `repeat(field_ref, options: FormRepeatOptions, cancel) -> FormRepeatResult`, `can_repeat(field_ref) -> bool` | Swift, Kotlin, .NET (D-1) | CU-C6 5 |
| new records | `FormRepeatOptions { pages: FormRepeatPages, as_: Option<FormRepeatAs> }`, `FormRepeatPages::{All, Pages(Vec<PageRef>)}`, `FormRepeatAs::{Boxes, Fields}`, `FormRepeatResult { fields: Vec<FormField>, widgets: Vec<AnnotationRef>, widgets_json, dropped_json }` on `FormDuplicateResult`'s pattern (`ffi.rs:1495`) | Swift, Kotlin, .NET | CU-C6 5 |
| `SignatureHandle` (`crates/plugins/signature/src/ffi/mod.rs`) | `finish(options: SignatureFinishOptions, signer, cancel) -> SignatureFinishResult`, `can_finish() -> bool`, as `sign` takes its signer (`mod.rs:396`) | Swift only (D-2) | CU-C6 4 |
| new records | `SignatureFinishOptions { field, signer, certify, lock, timestamp }` as `SignatureSignInput`'s; `SignatureFinishResult::{Signed { field, result }, Incomplete { missing: Vec<FormField>, invalid: Vec<FormInvalidValue> }}` (`FormInvalidValue` exists, `crates/plugins/form/src/ffi.rs:1090`) | Swift | CU-C6 4 |
| `SignatureMode` (`crates/plugins/signature/src/ffi/records.rs:122`) | add `Finish` | Swift (and the record is shared, so Kotlin's bindings regenerate) | CU-C6 4 |
| `SignatureSignInput` and the prepare input | `mark` becomes optional | Swift | CU-C6 4 |
| `epdf-web`, `packages/core-wasm` | the harness members in CU-C6 6; a test per call in `crates/epdf-web/tests/` (`form_assignment.rs` is the pattern) | browser (D-1, D-2) | CU-C6 6 |

Tests per platform, each new call at least once: repeat a text field onto all pages as boxes and
undo it; repeat an image field as fields; read `has_values_list` on a radio group; `can_repeat` on
a signature field (false). Swift adds `finish()` on a form with a required empty field
(`incomplete`) and on a filled one (`signed`), and `can_finish`. Files: Swift
`platforms/apple/EmbedPDF/Sources/EmbedPDF/Plugins/{Form,Signature}.swift` and their tests,
`check-swift-api-coverage.py`; .NET
`platforms/dotnet/EmbedPDF.Viewer/Plugins/Form.{cs,Types.cs,Ffi.cs}`, `PublicAPI.Unshipped.txt`,
`csharp-api-coverage.json`; Kotlin `platforms/android/embedpdf/embedpdf/src/main/kotlin/com/embedpdf/`
and `src/test/kotlin/com/embedpdf/FormTest.kt`. CU-C8 also checks #62's native form layer: a field
repeated as boxes needs a box on every page it lands on.

## Evidence

Head tested: `e5758ffbe`. Logs in `/workspaces/logs/CU-C3/` in the container; scripts in
[`../scripts/cu-c3/`](../scripts/cu-c3/), 2026-11-30's with a header line added and the ranges of
`gaps.py`, `runner-tests.py` and `capability-gaps.py` moved to `2011f746d..7b7201308`. Hashes are
sha256, first 8.

| Check | Command | Exit | Log | sha256 |
|---|---|---|---|---|
| Generator check before the fix | `pnpm run vectors:check` | 1 | `vectors-check-pre.log` (after `bd824d12e`'s edits, before the regeneration) | `184c98ac` |
| Regen x2 | `regen2x.sh /workspaces/wt/CU-C2 regen1` | 0 | `regen1/determinism.log` | `e1c70703` |
| Engine runs | | | `regen1/engregen-run{1,2}.sha` | `a42ba2a9`, `a42ba2a9` |
| Plugin runs | | | `regen1/plugregen-run{1,2}.sha` | `408583b7`, `408583b7` |
| Engine vector review | `zcasediff.mjs`, `diffpaths.mjs`, `errgrep.mjs` | 0 | `eng-casediff.log`, `eng-diffpaths.log`, `eng-errgrep.log` | `4401732b`, `c8193615`, `94c1d153` |
| Plugin vector review | same | 0 | `plug-casediff.log`, `plug-diffpaths.log`, `plug-errgrep.log` | `ef289ab0`, `10862967`, `645dd397` |
| Coverage x2 and check | `pnpm run coverage` twice, `coverage:check` | 0, 0, 0 | `coverage-run{1,2}.log`, `coverage-check.log` | `ac344eb7` (check) |
| After suite | `after.sh /workspaces/wt/CU-C2 after` | 0 (script) | `after/cargo.log`, `after/cargo.summary` | `32955b35`, `c5aaff33` |
| Engine `:check` | (in `after.sh`) | | `after/engconf.all` | `27a10bbd` |
| Plugin checks | (in `after.sh`) | | `after/plugconf.all` | `09dd3f6f` |
| `replay:check` | (in `after.sh`) | 1 | `after/plugconf.replay:check.log` | `d08fd439` |
| Failures by crate and case | `cargo-by-crate.py`, `replay-cases.py`, `replay-causes.py` | 0 | `after/cargo-by-crate.tsv`, `after/replay-cases.tsv`, `after/replay-causes.txt` | `6c4977d3`, `fa55388b`, `97129746` |
| Coverage gaps | `python3 gaps.py` | 0 | `coverage-gaps.txt` | `e83b91b9` |
| Runner tests | `python3 runner-tests.py` | 0 | `runner-tests.tsv` | `ac32ce9d` |
| Capability gaps | `python3 capability-gaps.py` | 0 | `capability-gaps.txt` | `aa337521` |
| i18n strings | `bash i18n-strings.sh /workspaces/wt/CU-C2` | 0 | `i18n-strings.log` | `0f125349` |
| Evidence at base | `evrun.sh /workspaces/wt/base base` | 0 | `ev-base/summary.txt` | `bc2809bc` |
| Evidence after regen | `evrun.sh /workspaces/wt/CU-C2 regen` | 0 | `ev-regen/summary.txt` | `aa570f2b` |

## Known gaps

- The signature suite's default `apply` answer names Sig2 for every fill, Sig4's included
  (CU-C3-D1).
- The evidence archives carry 9 extra failures until CU-C6 (CU-C3-D3).
- The plugin failure counts are first differences; more may sit behind `draft.start` and
  `handleLayout`.
- Whether the signing-flow runner already passes against the Rust engine is unknown until CU-C5
  gives it a vector.
- The 2 expired OCSP fixtures in `@embedpdf/core-signature` still fail; TS tests were not rerun.
- `rust-coverage:check` was not run, as in the earlier runs.
