# CU-C3: vectors and the work order

The engine vectors and the plugin vectors were each regenerated twice, byte-identical both times,
after three generator files were brought in line with upstream (CU-C3-D1). All 36 engine `:check`
scripts and all 4 plugin checks pass again. `cargo test --workspace` goes from 3,699 passed and 5
failed at the merge to 3,656 passed and 48 failed: 12 in `epdf-engine`, 36 in 12 plugin crates. No
Rust changed. Nearly every failure is a member the TypeScript rows or state gained: `assignment`,
`lockedBy`, `placeholder` and `takesImage` on field rows, `designAssignment` and `ghostIn` in plugin
state. The five start-state failures were runtime #135's extra object, and the regeneration closes
them (CU-C3-D3). The new behaviour has no Rust pass at all yet: 45 runner tests were added and 5
changed, and 561 plugin lines upstream added run in no vector. The work order is the last section.
Decisions are in [`../decisions/CU-C3.md`](../decisions/CU-C3.md).

## Commits

| Commit | Summary |
|---|---|
| `1a8969b9e` | Generators follow upstream: `FIELD_ASSIGNMENT_SINCE`, `FIELD_PLACEHOLDER_SINCE`; form fixtures with `assignment`, `lockedBy`, `placeholder`, `takesImage`, `grouped()`; `hasMark` (CU-C3-D1) |
| `5be5d112a` | Engine vectors regenerated: 12 files |
| `1e81b84fb` | Plugin vectors regenerated: 34 files |
| `74a01d772` | `vectors/coverage.json` regenerated |
| the commit that adds this file | CU-C1, CU-C2 and CU-C3 records, results and scripts |

Made in container `embed-pdf-catchup1130`, worktree `/workspaces/wt/CU-C2`, on
`research/catchup-2026-11-30-plugins` after the merge `3c5a595f5`.

## Generator fixes

| Break | Upstream | Fix |
|---|---|---|
| `changes:check` stops: `ANYONE_FIELDS_SINCE` is no export of `wire/apiVersion.ts` | #1166, #1173 | import `FIELD_ASSIGNMENT_SINCE` and `FIELD_PLACEHOLDER_SINCE`; `changes/kinds.json` records `fieldAssignmentSince` and `fieldPlaceholderSince` |
| 8 `typecheck` errors in `form-current-fixtures.ts`: fixtures carry `forAnyone`, lack `assignment`, push buttons lack `takesImage` | #1166, #1168, #1173, #1177; upstream's fixtures in `packages/plugin/form/test/*.test.ts` | the fixture base as upstream's (`assignment: { kind: 'unassigned' }`, `lockedBy: null`, `placeholder: null`), `takesImage: false`, overrides through `grouped()` |
| 1 `typecheck` error at `form-core.ts:192`: `PageWidget` lacks `hasMark` | `dedc7c971` | `hasMark: false` |

`tooling/engine-conformance`'s own `typecheck` still reports the 2 `TS2352` errors it has at
`4fd07c5f4` (CU-C2 report); they are not this range's.

## Engine vectors

`regen2x.sh` ran every engine generator group twice: identical logs, identical sha256 lists over
70 files (`regen1/engregen-run{1,2}.sha`, both `a3159d96`), every group `ok`. 12 files changed. No
vector gained an error string (`eng-errgrep.log`).

| Files | Change | Upstream |
|---|---|---|
| `forms/{snapshot,write,field,apply}`, `changes/{anyone-fields,field-groups,field-purpose-format,form-copy,picture-buttons,signature-mark,widget-rotation}` | every field row loses `forAnyone` and gains `assignment` (`{ kind: 'unassigned' }`, `'anyone'`, or `'group'` with its `groupId`), `lockedBy: null` and `placeholder: null` | #1166, #1168, #1173 |
| `forms/snapshot`, `changes/{form-copy,picture-buttons}` | push button rows gain `takesImage: false` | #1177 |
| `changes/{field-groups,field-purpose-format,form-copy,picture-buttons}` | objects a write makes are numbered one higher | runtime `a0b1daa34` #135 (CU-C3-D3) |
| `changes/anyone-fields` | 5 cases that recorded `InvalidArg` now record a create that succeeds, 2 undo cases record no change: the cases send `forAnyone`, which the engine no longer knows | #1166 (CU-C3-D2) |
| `changes/kinds` | `anyoneFieldsSince` becomes `fieldAssignmentSince` and `fieldPlaceholderSince`, both `3.5`; `apiVersion` stays `3.4` | #1166, #1173 |

`wire/requests.json` did not change: no wire case sends a field draft or patch.

## Plugin vectors

`TZ=UTC pnpm run vectors` twice: identical sha256 lists over 128 files, `prelude.js` included
(`regen1/plugregen-run{1,2}.sha`, both `e1996097`). 34 vector files changed, the 32
CU-C2's `vectors:check` named plus `core/acrojs` and `plugins/actions-dispatcher`, whose stale rows
the generator records from the engine; `prelude.js` did not change. No error strings
(`plug-errgrep.log`). `pnpm run coverage` twice gave the same `coverage.json` (sha256 `004e55df`).

| Vector files | Change | Upstream |
|---|---|---|
| every annotation, link, measurement, redaction, signature, stamp, attachment and commands file that traces state | the annotation plugin's state gains `ghostIn: null` | #1170 (`23f6a421f`), #1180 (`82ee9d2fc`) |
| `plugins/form-{design,groups}` | the form plugin's state has `designAssignment` in place of `designGroup` | #1166 (`ae9ad789f`), #1171 |
| `core/acrojs`, `plugins/{actions-*,form-*,signature}` | engine field rows as in the engine vectors | #1166, #1168, #1173 |
| `core/annotation-view`, `plugins/annotation-markup` | a page item's `blend` (`"multiply"`) moves to the end | #1176 (`a64df3c13`) |
| `plugins/stamp-{api,placement}` | the annotation defaults gain `form-image`; 8 more state changes per case | #1178 |
| `plugins/commands/lists` | the list gains `annotation:disarm-stamp` | #1180 (`75da9497e`) |
| `plugins/{attachment,outline}` | 3 and 2 cases call `@@settled` where they called `@@turn` | inferred #1179 (`packages/core/main/src/mirror.ts`): neither plugin's TS changed |
| `plugins/annotation-hover` | the lender is asked for `painter`, not `version` | #1171 (`fb6a80a0f`, "say a lent record's paint in one call") |

## Tests

All in the container, `CARGO_TARGET_DIR=/workspaces/target`.

| Check | Merge (`3c5a595f5`) | Now (`74a01d772`) |
|---|---|---|
| `cargo test --workspace --no-fail-fast` | 3,699 passed, 5 failed, 2 ignored | 3,656 passed, 48 failed, 2 ignored |
| engine `:check` scripts | 31 of 36 | 36 of 36 (`engconf.all` hashes `27a10bbd`, as at `4fd07c5f4`) |
| plugin `vectors:check`, `coverage:check`, `test:harness`, `typecheck` | 1 of 4 | 4 of 4 (`coverage:check` after `74a01d772`) |
| plugin `replay:check` | not run | fails: 422 cases in 31 vector files |
| plugin evidence tests | 769 of 771 at `4fd07c5f4` | 745 of 771: the 2 known and 24 archive checks in 17 more files (CU-C3-D5) |
| TS `turbo run test` over `packages/**` | CU-C2's numbers | not rerun: no file under `packages/` changed |

Every failing test with its first difference, cause, PR and job is in
[`../results/CU-C3-cargo-failures.md`](../results/CU-C3-cargo-failures.md). A replay reports a
case's first difference only, so the plugin counts say where each crate starts, not how much is
behind it.

## Coverage gaps

[`../results/CU-C3-coverage-gaps.md`](../results/CU-C3-coverage-gaps.md) lists the 57 runner tests
upstream added, changed or removed and the 561 plugin lines no vector runs. No Rust test or vector
names `runFieldLocksConformance`, `runFieldPlaceholderConformance` or `runImageFieldConformance`,
`takesImage` or `lockedBy`. Of the uncovered plugin lines, 434 are in `plugin/form` (the new
`read/value-checks.ts`, `write/images.ts`, `write/prefill.ts`, `write/own-format.ts`,
`services/purposes.ts`, the realm wiring in `services/scripting.ts`), 67 in `plugin/signature`
(`tools/mark-place.ts`, `tools/armed-mark.ts`), 44 in `core/main` (`mirror.ts`, #1179's reload
queue) and 16 in `plugin/annotation`.

The i18n strings are a gap no check sees: `scripts/cu-c3/i18n-strings.sh` finds each of the eight
`crates/plugins/i18n/src/strings/<code>.json` 18 keys short of its `strings/<code>.ts` (74 against
56; none extra, none changed): `commands.annotation.disarmStamp`, `commands.tool.form-image`, the
seven `commands.tool.signer-*`, `form.anyone`, `form.hints.date-signed` and seven
`form.purposes.*`. The i18n vectors did not change, so no replay fails on them.

## Work order

CU-C4 and CU-C5 run in sequence on this branch; CU-C6 branches from CU-C4's tip; CU-C8 and CU-C9
follow CU-C7. TS sources named are under `packages/engine/{core,services,main}/src/` unless the
path says otherwise; Rust under `crates/epdf-engine/src/` unless it says otherwise.

### CU-C4: assignment, placeholder and locks (#1166, #1171, #1173, #1172, #1168, engine half of #1180)

Failing now, to fix: all 12 `epdf-engine` tests, apart from the `takesImage` member in
`form_reader` and `a_push_button_holds_a_picture`, which CU-C5 adds. Done when those pass and the
runner tests below have Rust passes.

1. `assignment` replaces `forAnyone` on every field row (D-1): `FieldAssignment` (`forms/assignment.ts`:
   `group`, `anyone`, `unassigned`; `assignmentOfGroup`, the misspelt-assignment refusal) in
   `features/forms/field.rs`, `snapshot.rs` (`readFormSnapshot.ts`), `anyone.rs` (becomes the
   assignment module), `features/changes/fields.rs` (`formChanges.ts`), `features/forms/write.rs`
   (`FormMutator.ts`, `createPlannedFields.ts`, `fieldGroups.ts`, `fieldAttribution.ts`),
   `features/transfer/{plan_form,form_bundle}.rs` (`FormBundle.ts`, `formFieldCreates.ts`,
   `FormCopier.ts`, `FormImporter.ts`), `auth/scope/resolver.rs` and `session/authority.rs`
   (`authority.ts`, `resolver.ts`: `fields:set-group:all` for anyone, a group's own right, form
   design for unassigned), `features/signature/mutator.rs` (`SignatureMutator.ts`). The file format
   is unchanged: `/GroupID` and `/ForAnyone` in `/EMBD_Metadata`. `groupId` stays as the shorthand.
   Also `crates/epdf-viewer-host/src/native_engine.rs` (6 `forAnyone` uses) and
   `crates/plugins/form/src/engine.rs` (13).
2. `placeholder` (#1173, #1172): `forms/placeholder.ts`, `fieldText.ts`; `/Placeholder` in
   `/EMBD_Metadata`, 1 to 256 characters, refused when none (empty or blank), taken by form design
   alone, kept by copy, export and import, refused on a field a signature locked and judged as a
   purpose is on one it covers and leaves open. Create, update, `expect` and undo.
3. `lockedBy` and the lock checks (#1168, engine half of #1180): `forms/lockedBy.ts`,
   `signature/protection.ts` (`fieldLockRefusing`, `fieldSignatureLockOf`, `FieldSignatureLock`),
   `forms/internal/signatureLocks.ts`, `widgetRows.ts`, `signature/internal/readSignatureModel.ts`,
   `DocumentSecurityService.ts` (`allowsField` takes the field with its `assignment` and `name`),
   `engine/main/src/document/LocalDocumentSecurityService.ts`, `engine/main/src/scope/ScopeGuard.ts`.
   In Rust: `features/signature/protection.rs` (`field_lock_for` exists), `session/security.rs`,
   `session/authority.rs`. A sign of a locked field is refused whatever the policy; a fill only
   under `signedDocumentPolicy: 'protect'`.
4. `crates/epdf-engine/src/features/changes/kinds.rs`: `ANYONE_FIELDS_SINCE` becomes
   `FIELD_ASSIGNMENT_SINCE` and `FIELD_PLACEHOLDER_SINCE` (`3.5`); fixes
   `every_change_kind_has_the_version_it_arrived_in`.
5. Rewrite the change generator's anyone-fields group (`af:*` in
   `tooling/engine-conformance/src/generate-change-vectors.ts`) to send `assignment`, following the
   new `runAnyoneFieldsConformance.ts`, and regenerate (CU-C3-D2). Then port the runner's 8 added
   and 3 changed tests (`crates/epdf-engine/tests/anyone_fields.rs` for the signing and hand-on
   ones), and give `runFieldPlaceholderConformance.ts` (13 tests) and
   `runFieldLocksConformance.ts` (4 tests) a generator group or Rust test files of their own.
6. The prediction half of #1166 and #1173 in `forms/predict.ts` and `forms/draft.ts`, `patch.ts`,
   `schema.ts`: `crates/plugins/form/src/sync/predict.rs` predicts with them (CU-C6 replays it, CU-C4
   writes the engine side it mirrors).

### CU-C5: image fields and undo appearance (#1177, #1185, #1184)

Failing now, to fix: `takesImage` in `form_reader` and `a_push_button_holds_a_picture`. Done when
the image-field, prediction and change vectors pass in Rust.

1. `takesImage` on push button rows, read from the widgets' press action as Acrobat's import-icon
   script (`forms/takesImage.ts`: `IMPORT_ICON_SCRIPT`, `imageFieldWidgetActions`, `takesImageOf`),
   written by create, update and `addWidget` (a widget added to an image field gets the script),
   refused while a press runs another action, on another kind, or beside a press action in one
   write; form design and no script right; copy, export and import keep it; undo is one step.
   TS: `forms/internal/buttonImage.ts`, `readFormSnapshot.ts`, `FormMutator.ts`, `formChanges.ts`,
   `transfer/{formCopy,planFormImport,formFieldCreates}.ts`, `dto/PdfAction.ts`,
   `dto/PdfLinkTarget.ts`, `annotation/resolve/applyAnnotationPatch.ts`. Rust:
   `features/forms/button_image.rs`, `features/forms/widgets.rs`, `features/action/` readers.
   18 `runImageFieldConformance.ts` tests.
2. Widget prediction for image fields (`forms/predict.ts`, `widgets.ts`): the 1 added and 1
   changed `runFormPredictionConformance.ts` rows.
3. #1184: the undo round trips in `runChangeConformance.ts` now compare what a page draws
   (`conformance/appearanceRasters.ts`); on runtime `571ae44f4` the redraw writes new streams, so
   these should pass once the Rust undo restores the same objects. #1185: the added change test
   (a page's drawings read after its delete was undone). Both go into `document_apply.rs` or the
   change vectors.
4. The member order of `PdfAction` (`subtype` after `destination` or `uri`) if the engine emits
   actions in rows; the engine vectors don't show it, the annotation-core ones do (CU-C6 item 4).

### CU-C6: plugin crates (D-2, D-3, #1179)

Failing now, to fix: the 36 plugin tests in 12 crates. Done when `replay:check` passes, the 561
uncovered lines have generator cases, and the evidence archives are re-pinned (CU-C3-D5).

1. `epdf-plugin-annotation` (`crates/plugins/annotation`): `ghostIn` in state and
   `hoverGhostIn(place)` on the host lens (`tools/ghost.ts`, #1170, #1180), `paintOf` and
   `toolPaintOf` on the lender contract in place of `painter` (`host-contract.ts`, #1171), the
   `annotation:disarm-stamp` command and Escape (`commands.ts`, `75da9497e`), `into` on
   `ImageGhost` (`write/stamps.ts`, `read/view.ts`), the `form-image` tool defaults
   (`tools/definitions.ts`, #1178). First differences: 157 of 158 scenario cases, 5 pure, 3
   repository.
2. `epdf-plugin-form` (`crates/plugins/form`): `designAssignment` state and `getDesignAssignment`,
   `setDesignAssignment`, `assign`, `canAssign` (`services/groups.ts`, `write/groups.ts`), purposes
   (`services/purposes.ts`, `listPurposes`), `isDesigning` and `getLayerMode`
   (`services/design.ts`, `23f6a421f`), `validateValues` (`read/value-checks.ts`, `dedc7c971`) in
   a scratch realm (#1181, item 6), `prefill` (`write/prefill.ts`), `setButtonImage` and the image
   field (`write/images.ts`, `imageBox` on `widgetAt`, #1178), `write/own-format.ts`,
   `write/cancelled.ts`, `hasMark` on widget rows and fill items, box looks (`tintColor`,
   `anyoneTintColor`, `placeholder`, `required` colours, `services/looks.ts`), form tools
   (`tools/definitions.ts`, the `tools` setting), the signer tools (`signer-` ids, #1182). 7
   tests, 142 first differences.
3. `epdf-plugin-signature` (`crates/plugins/signature`): `tools/mark-place.ts` (new),
   `tools/armed-mark.ts` (an armed mark into a field, no placeholder under its preview),
   `services/authority.ts`, `write/{fill,place}.ts` (image fields), `contract.ts`. 6 tests.
4. `epdf-annotation-core` (`crates/plugins/annotation-core`): the `PdfAction` member order
   (`subtype` after `destination` or `uri`), `blend` last on page items
   (`packages/core/annotation/src/view.ts`, #1176), `frame.ts`, `record/defaults.ts`, `types.ts`.
   3 tests, 20 cases.
5. `epdf-kernel` ports `packages/core/main` (`crates/epdf-kernel/src/lib.rs`: "`packages/core/main`
   in Rust"); `crates/epdf-kernel/src/mirror.rs` is `mirror.ts`. #1179 (`d7d0e4aa0`: `2a2b94f5e`,
   `5b58d76d3`, `6168753dd`, `5198b9e90`, `f12678421`): keep what was confirmed while a page reload
   ran, queue events during a page reload as during a full load, fold them at once, draw kept
   changes in order and a waiting change in its event's place. Also `clock.ts`, `permissions.ts`,
   `context.ts`, `types.ts`, `testing.ts`. The `@@settled` callbacks in `attachment` (3) and
   `outline` (2) are most likely this; 38 of `mirror.ts`'s added lines run in no vector.
6. `epdf-plugin-actions` (`crates/plugins/actions`, sandbox in `crates/plugins/acrojs`):
   `createScratchScriptRealm()` on the host lens and `ScratchScriptRealm` with `destroy()`
   (`packages/plugin/actions/src/host-contract.ts`, `scripting/realm.ts`, #1181, D-3): the
   document's policy, environment and name-tree scripts in a sandbox of its own, run once on a
   budget of their own; the caller destroys it. 1 test. The plan's named risk is the realm's
   lifetime in the acrojs sandbox.
7. `epdf-plugin-commands` (`packages/plugin/commands/src/standard.ts`), `epdf-plugin-stamp`
   (`contract.ts`), `epdf-plugin-attachment`, `-link`, `-measurement`, `-outline`, `-redaction`:
   their failures are `ghostIn` and the kernel order above; fix 1 and 5 first and rerun.
8. `epdf-plugin-i18n`: regenerate the eight `crates/plugins/i18n/src/strings/<code>.json` from
   `packages/plugin/i18n/src/strings/<code>.ts` (18 keys each), and add a check, since no vector
   catches it.
9. `epdf-plugin-history`: nothing; upstream changed no `packages/plugin/history` file in the range.
10. Generator cases for the 561 uncovered lines, then the evidence re-pin (CU-C3-D5).

### Plugin members the framework and viewer call that `core-wasm` can't reach

`core-wasm` reaches a Rust plugin's capability through its harness's member list
(`crates/plugins/<id>/src/harness{.rs,/mod.rs}`, `const MEMBERS`). `scripts/cu-c3/capability-gaps.py`
compares each list with the `*Capability` interfaces of the plugin's `contract.ts` and
`host-contract.ts` (`/workspaces/logs/CU-C3/capability-gaps.txt`). New upstream and missing in Rust:

| Plugin | Member | Called by (outside tests) |
|---|---|---|
| form | `getLayerMode` | `packages/framework/{react/src/form.tsx,angular/form/src/form-layer.ts,angular/form/src/widget-box.ts,svelte/src/form/FormLayer.svelte,svelte/src/form/WidgetBox.svelte,vue/src/form/FormLayer.vue,vue/src/form/widget-box.ts}` |
| form | `isDesigning` | `packages/viewer/chrome/src/config/commands.ts`, `packages/viewer/chrome/src/ui/form-design-panel.tsx` |
| form | `assign`, `listPurposes`, `prefill`, `setDesignAssignment`, `validateValues` | `packages/framework/angular/form/src/form.ts` |
| form | `canAssign`, `getDesignAssignment`, `setButtonImage` | none outside the plugin |
| annotation | `hoverGhostIn` | the signature plugin (`packages/plugin/signature/src/tools/armed-mark.ts`) and `packages/plugin/annotation/src/connect.ts` |
| actions | `createScratchScriptRealm` | the form plugin's `validateValues` |

The script's other counts (annotation 46, form 1 missing already at `cda9e82a4`) are nested
capabilities and members served through other harness lists; they predate this range. Every new
member goes to CU-C6 with its crate; CU-C7 checks them in the rust viewer.

### CU-C8 and CU-C9: what each wrapper exposes

Kotlin (`platforms/android`), .NET (`platforms/dotnet`) and Swift (`platforms/apple`) reach forms
through the form plugin's UniFFI records in `crates/plugins/form/src/ffi.rs` and
`crates/plugins/form/src/ffi/editing.rs`, built by `epdf-uniffi`; the browser through `epdf-web` and
`packages/core-wasm`, which pass rows as JSON. `epdf-capi`, `epdf-uniffi` and `epdf-node` name no
field member (`git grep` for `group_id`, `groupId` finds none there).

| Surface | Rust today | Change | Owner of the behaviour |
|---|---|---|---|
| `FormField.for_anyone: bool` (`ffi.rs:338`) | present | becomes `assignment: FormFieldAssignment` (`Group { group_id }`, `Anyone`, `Unassigned`), `group_id` kept (D-1, no shim) | CU-C4 1 |
| `FormCreateFieldInput.for_anyone` (`ffi.rs:976`), `FormFieldPatch.for_anyone` (`ffi.rs:1098`) | present | `assignment: Option<FormFieldAssignment>` | CU-C4 1 |
| `placeholder: Option<String>` on `FormField`, create input and patch | absent | add | CU-C4 2 |
| `locked_by: Option<FormFieldSignatureLock>` (`signature_index`, `source`) on `FormField` | absent | add | CU-C4 3 |
| `takes_image: bool` on `FormFieldDetail::Pushbutton` (`ffi.rs:224`, beside `has_image`), and on create input and patch | absent | add | CU-C5 1 |
| `FormHandle` methods: `assign`, `can_assign`, `design_assignment`, `set_design_assignment` (replacing `design_group`, `set_design_group`), `is_designing`, `layer_mode`, `list_purposes`, `validate_values`, `prefill` | absent | add, with the result records (`FormValuesValidation`, `FormPrefillResult`, `FormPurpose`) | CU-C6 2 |
| `set_button_image` (`ffi/editing.rs:363`) | present | unchanged; the plugin now has the verb too (`setButtonImage`, #1178) | CU-C6 2 |
| `epdf-web` and `packages/core-wasm` | rows as JSON | the new members pass through; the capability members above are CU-C6's | CU-C6 |

Tests to change with D-1: `platforms/apple/EmbedPDF/Tests/EmbedPDFTests/PictureButtonsTests.swift`
(13 `forAnyone` lines), `platforms/dotnet/EmbedPDF.Viewer.Tests/PictureButtonsTests.cs` (11),
`platforms/android/embedpdf/embedpdf/src/test/kotlin/com/embedpdf/PictureButtonsTest.kt` (11),
`platforms/android/.../androidTest/kotlin/com/embedpdf/DeviceViewerTest.kt` (2),
`platforms/dotnet/EmbedPDF.Viewer/Plugins/Form.{Types,Ffi}.cs` and `PublicAPI.Unshipped.txt`, plus
`crates/plugins/form/tests/ffi.rs` (10) and `crates/epdf-web/tests/picture_buttons.rs` (9). Each
platform needs a test per new call: create and update with an assignment and a placeholder, read
`locked_by` after a signing, set `takes_image`, `validate_values` and `prefill`.

## Evidence

Head tested: `74a01d772` (cargo, engine `:check`, replay at `1e81b84fb`; the plugin checks'
`coverage:check` again after `74a01d772`). Logs in `/workspaces/logs/CU-C3/` in the container;
scripts in [`../scripts/cu-c3/`](../scripts/cu-c3/), 2026-11-27b's with their header updated and
`gaps.py`'s range moved to `cda9e82a4..2011f746d`, plus four new ones (`runner-tests.py`,
`capability-gaps.py`, `replay-causes.py`, `i18n-strings.sh`). Hashes are sha256, first 8.

| Check | Command | Exit | Log | sha256 |
|---|---|---|---|---|
| Regen x2 | `regen2x.sh /workspaces/wt/CU-C2 regen1` | 0 | `regen1/determinism.log` | `8b637f96` |
| Engine runs | | | `regen1/engregen-run{1,2}.sha` | `a3159d96`, `a3159d96` |
| Plugin runs | | | `regen1/plugregen-run{1,2}.sha` | `e1996097`, `e1996097` |
| Engine vector review | `zcasediff.mjs`, `diffpaths.mjs`, `errgrep.mjs` | 0 | `eng-casediff.log`, `eng-diffpaths.log`, `eng-errgrep.log` | `43d058ff`, `ae4c8de6`, `d38bf317` |
| Plugin vector review | same | 0 | `plug-casediff.log`, `plug-diffpaths.log`, `plug-errgrep.log` | `ef02b859`, `b1cf7136`, `ff0a84a5` |
| Coverage x2 and check | `pnpm run coverage` twice, `coverage:check` | 0, 0, 0 | `coverage-run{1,2}.log`, `coverage-check.log` | `92e00e42` (check) |
| After suite | `after.sh /workspaces/wt/CU-C2 after` | 0 (script) | `after/cargo.log`, `after/cargo.summary` | `01d3ded0`, `0cb5526a` |
| Engine `:check` | (in `after.sh`) | | `after/engconf.all` | `27a10bbd` |
| Plugin checks | (in `after.sh`) | | `after/plugconf.all` | `516bab00` |
| `replay:check` | (in `after.sh`) | 1 | `after/plugconf.replay:check.log` | `c73a8ee1` |
| Failures by crate and case | `cargo-by-crate.py`, `replay-cases.py`, `replay-causes.py` | 0 | `after/cargo-by-crate.tsv`, `after/replay-cases.tsv`, `after/replay-causes.txt` | `917751c5`, `1170ce47`, `b6c4a2c2` |
| Coverage gaps | `python3 gaps.py` | 0 | `coverage-gaps.txt` | `ba69a523` |
| Runner tests | `python3 runner-tests.py` | 0 | `runner-tests.tsv` | `8544e709` |
| Capability gaps | `python3 capability-gaps.py` | 0 | `capability-gaps.txt` | `8ee5b1ea` |
| i18n strings | `bash i18n-strings.sh /workspaces/wt/CU-C2` | 0 | `i18n-strings.log` | |
| Evidence at base | `evrun.sh /workspaces/wt/base base` | 0 | `ev-base/summary.txt` | `6290cd61` (as at `d250a68e3` and `0afd87825`) |
| Evidence after regen | `evrun.sh /workspaces/wt/CU-C2 regen` | 0 | `ev-regen/summary.txt` | `605ff972` |

## Known gaps

- `changes/anyone-fields.json` records `forAnyone` ignored until CU-C4 rewrites its cases
  (CU-C3-D2).
- The evidence archives carry 24 extra failures until CU-C6 (CU-C3-D5).
- The `@@settled` cause in `attachment` and `outline` is inferred from which TS changed, not traced.
- The plugin failure counts are first differences; more may sit behind `ghostIn` and
  `designAssignment`.
- The 2 expired OCSP fixtures in `@embedpdf/core-signature` (CU-C2) still fail; TS tests were not
  rerun.
- `rust-coverage:check` was not run, as in the 2026-11-27 and 27b runs.
