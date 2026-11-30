# CU-C3 decisions

Decisions made while regenerating the vectors for upstream `2011f746d` and writing the work order
for CU-C4 to CU-C9.

## CU-C3-D1. The generators follow upstream before the regeneration

Decision: `1a8969b9e` changes three generator files, each to follow a change upstream made in its
own code or tests. `tooling/engine-conformance/src/generate-change-vectors.ts` imports
`FIELD_ASSIGNMENT_SINCE` and `FIELD_PLACEHOLDER_SINCE` (upstream removed `ANYONE_FIELDS_SINCE` in
#1166) and records them in `changes/kinds.json` as `fieldAssignmentSince` and
`fieldPlaceholderSince`, in place of `anyoneFieldsSince`.
`tooling/plugin-conformance/src/suites/form-current-fixtures.ts` gives every fixture field
`assignment: { kind: 'unassigned' }`, `lockedBy: null` and `placeholder: null` in place of
`forAnyone: false`, gives push buttons `takesImage: false`, and passes each fixture's overrides
through a local copy of upstream's `grouped()` (`packages/plugin/form/test/helpers/grouped.ts`), so
a fixture that names a group gets that group's assignment. `form-core.ts`'s `picture` widget gains
`hasMark: false` (`dedc7c971`).
Reason: without the import fix `changes:check` stops on a `SyntaxError` and no change vector can be
regenerated; without the fixture fix `typecheck` reports 9 errors and the fixture rows lack the
members every engine row now has. The 2026-11-27b ruling (its CU-C3-D1, reversed) is that a fix
of this kind is port tooling, not an upstream TS edit; `packages/**` is untouched.
Cost: `changes/kinds.json` drops `anyoneFieldsSince`, so `change_ops`'s
`every_change_kind_has_the_version_it_arrived_in` fails until CU-C4 renames the Rust constant.
Reverse: revert `1a8969b9e` and regenerate.

## CU-C3-D2. The anyone-fields change cases are regenerated as they are, and rewritten in CU-C4

Decision: the change generator's anyone-fields group (`generate-change-vectors.ts`, the cases with
ids `af:*`) still sends `forAnyone` in drafts and patches. It was regenerated unchanged. Upstream's
engine no longer knows `forAnyone`: it ignores the member, so 5 cases that recorded an
`InvalidArg` refusal now record a create that succeeds, 2 undo cases record no change, and every
row reads `assignment` (`/workspaces/logs/CU-C3/eng-diffpaths.log`). CU-C4 rewrites the group to
send `assignment`, following the new `runAnyoneFieldsConformance.ts` (8 tests added, 3 changed, 7
removed), and regenerates.
Reason: rewriting the cases is porting upstream's new runner into vectors, which the plan gives to
CU-C4 ("the anyone-fields … vectors pass in Rust"), and it moves those vectors again either way.
Holding the file back instead would leave `changes:check` red.
Cost: until CU-C4, `changes/anyone-fields.json` records `forAnyone` being ignored, which is
upstream's behaviour for that input but not what the cases' `covers` texts describe. Nobody should
read those 15 cases as the anyone-field contract.
Reverse: rewrite the group now.

## CU-C3-D3. The five start-state `change_ops` failures are runtime #135, and the regeneration closes them

Decision: the object-number differences CU-C2 saw are taken as runtime `a0b1daa34`'s #135 (a widget
gets a new appearance stream on redraw, one more object), and no Rust change is planned for them.
Reason: the regenerated vectors, recorded by the TypeScript engine on the same runtime, move the same
objects up by one (`forms_copy` `an-undo-takes-the-copies-away` 88 to 89, `field-groups` 78 to 79,
`field-purpose-format` 102 to 103, `picture-buttons` 89 to 90), and the Rust replay produced those
numbers before the regeneration.
Cost: none.
Reverse: none needed.

## CU-C3-D4. Work is routed by crate and PR, with the plan's jobs as the frame

Decision: the work order puts every engine read and write of `assignment`, `placeholder` and
`lockedBy` (#1166, #1171, #1173, #1168, the engine half of #1180) in CU-C4; `takesImage`, the
import-icon script, widget prediction and the #1184 and #1185 change cases in CU-C5; every plugin
crate change, #1179's mirror in `epdf-kernel` and #1181's scratch realm in `epdf-plugin-actions` in
CU-C6; the wrapper surface in CU-C8 and Swift in CU-C9.
Reason: the plan's job lines, applied to the failures measured here. The plan names CU-C7 as
integration and CU-C8, CU-C9 as wrappers; the brief's "CU-C8/CU-C9 (wrappers)" agrees.
Cost: CU-C4 and CU-C5 share `readFormSnapshot` and the field row code, as in 27b.
Reverse: move items between jobs; each is listed with its files.

## CU-C3-D5. The evidence archives are not re-pinned here

Decision: the plugin evidence tests run at 745 of 771 after the regeneration (769 of 771 at
`4fd07c5f4`, the same 2 known failures in `current-suites.test.ts`). The 24 new failures in 17 files
are archive checks: pinned vector and source digests, and 3 recorded TypeScript shapes
(`form-current.test.ts` "current-form-confirmation-refusal-and-permission" and "indexes use current
refs…", `form-live.test.ts` "current required validation orders missing fields…", which now see
`designAssignment` and `validate()`'s `required`). They stay until CU-C6, as in 2026-11-27b
(its CU-C3-D4).
Reason: the plugin vectors move again when CU-C4 rewrites the anyone-fields cases (CU-C3-D2) and
when CU-C6 adds generator cases for the 561 uncovered lines, so a re-pin now would be repeated.
Cost: CU-C4 and CU-C5 run with 26 evidence failures instead of 2; CU-C6 owns the re-pin
(`scripts/cu-c3/srcpins.py`, `owners.py`, `chainpins.py`, `restamp.mts`, `repin-loop.sh`, copied
from 2026-11-27b).
Reverse: run the 2026-11-27 re-pin sequence now.
