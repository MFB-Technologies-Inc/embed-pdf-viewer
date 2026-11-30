# CU-C3: conformance cases and plugin lines with no Rust pass

## Engine runner tests

`scripts/cu-c3/runner-tests.py` lists every `test(...)` in
`packages/engine/core/src/conformance/run*.ts` that `cda9e82a4..2011f746d` added, removed or changed
(its body text differs). 57 rows: 45 added, 5 changed, 7 removed. None of the added or changed has a
Rust pass: no Rust test or vector names the three new runners (`git grep` for each runner name,
`takesImage`, `lockedBy` under `crates/` and `platforms/` finds nothing), and the changed and
removed anyone-fields tests are the ones the change generator's `af:*` cases still encode with
`forAnyone` (CU-C3-D2).

| Runner | Tests at `2011f746d` | Added | Changed | Removed |
|---|---|---|---|---|
| `runAnyoneFieldsConformance` | 20 | 8 | 3 | 7 |
| `runChangeConformance` | 47 | 1 | 1 | 0 |
| `runFieldLocksConformance` (new) | 4 | 4 | 0 | 0 |
| `runFieldPlaceholderConformance` (new) | 13 | 13 | 0 | 0 |
| `runFormPredictionConformance` | 3 | 1 | 1 | 0 |
| `runImageFieldConformance` (new) | 18 | 18 | 0 | 0 |

The changed `runChangeConformance` test is the parameterized undo round trip
("`${name}`: undo gives the state before, the undo's undo the state after"), which #1184
(`5b371fcff`) makes compare what a page draws (`appearanceRasters.ts`); the added one is #1185's
("reading a page's drawings after its delete was undone leaves the undo's undo to delete it"). The
two prediction rows are #1177's widget prediction for image fields.

| Runner | Status | Test | Job |
|---|---|---|---|
| `runAnyoneFieldsConformance` | added | the assignment reads from a field's /EMBD_Metadata, never anyone beside a group or on a signature field | CU-C4 |
| `runAnyoneFieldsConformance` | changed | a required one is every signer’s to fill in, and locks once it holds a value | CU-C4 |
| `runAnyoneFieldsConformance` | changed | an image field is every signer’s to fill in, and locks once it holds a picture | CU-C4 |
| `runAnyoneFieldsConformance` | added | a field is for one of three, and a signature field is never for anyone | CU-C4 |
| `runAnyoneFieldsConformance` | added | an assignment, or the groupId shorthand, works from any assignment | CU-C4 |
| `runAnyoneFieldsConformance` | added | anyone takes fields:set-group:all, a group its own right, unassigned form design | CU-C4 |
| `runAnyoneFieldsConformance` | added | an undo puts the assignment back whole, also after a later change to the field | CU-C4 |
| `runAnyoneFieldsConformance` | changed | an undo leaves a newer assignment as it is and puts the rest back | CU-C4 |
| `runAnyoneFieldsConformance` | added | an update that expects an assignment applies only where it holds | CU-C4 |
| `runAnyoneFieldsConformance` | added | a copy keeps its assignment, which takes the right to give it | CU-C4 |
| `runAnyoneFieldsConformance` | added | an export carries the assignment, and an import keeps it under the right rights | CU-C4 |
| `runAnyoneFieldsConformance` | removed | the fact reads from a field's /EMBD_Metadata, never with a group or on a signature field | CU-C4 |
| `runAnyoneFieldsConformance` | removed | a field in a group, or a signature field, is never for anyone | CU-C4 |
| `runAnyoneFieldsConformance` | removed | marking one takes fields:set-group:all; unmarking takes form design | CU-C4 |
| `runAnyoneFieldsConformance` | removed | an undo puts the fact back, also after a later change to the field | CU-C4 |
| `runAnyoneFieldsConformance` | removed | an update that expects the fact applies only where it holds | CU-C4 |
| `runAnyoneFieldsConformance` | removed | a copy keeps the fact, which takes the right to mark it | CU-C4 |
| `runAnyoneFieldsConformance` | removed | an export carries the fact, and an import keeps it under the right rights | CU-C4 |
| `runChangeConformance` | changed | ${name}: undo gives the state before, the undo's undo the state after | CU-C5 |
| `runChangeConformance` | added | reading a page's drawings after its delete was undone leaves the undo's undo to delete it | CU-C5 |
| `runFieldLocksConformance` | added | a field read names the signature that locked it, read-only or not | CU-C4 |
| `runFieldLocksConformance` | added | the fill and sign checks answer as the write does | CU-C4 |
| `runFieldLocksConformance` | added | after a signing, the read and the checks follow its lock | CU-C4 |
| `runFieldLocksConformance` | added | where signatures are judged but not enforced, a fill goes through and a signing does not | CU-C4 |
| `runFieldPlaceholderConformance` | added | a placeholder reads from /EMBD_Metadata, on any kind of field | CU-C4 |
| `runFieldPlaceholderConformance` | added | a create names a placeholder on every kind, and it survives a save | CU-C4 |
| `runFieldPlaceholderConformance` | added | an update sets a placeholder, keeps it when left out, and null takes it away | CU-C4 |
| `runFieldPlaceholderConformance` | added | a placeholder that is none is refused, and nothing is written | CU-C4 |
| `runFieldPlaceholderConformance` | added | text in any language survives a write, a save and a reopen | CU-C4 |
| `runFieldPlaceholderConformance` | added | a fill leaves the placeholder, and it is never the value | CU-C4 |
| `runFieldPlaceholderConformance` | added | undo puts a placeholder back, and its undo sets it again | CU-C4 |
| `runFieldPlaceholderConformance` | added | an update that expects a placeholder applies only to a field that has it | CU-C4 |
| `runFieldPlaceholderConformance` | added | a copy keeps a placeholder | CU-C4 |
| `runFieldPlaceholderConformance` | added | an export and an import keep a placeholder, with form design alone | CU-C4 |
| `runFieldPlaceholderConformance` | added | it takes form design: enough on its own, and refused without it | CU-C4 |
| `runFieldPlaceholderConformance` | added | a field a signature locked takes no placeholder, as it takes no purpose | CU-C4 |
| `runFieldPlaceholderConformance` | added | on a field a signature covers and leaves open, it is written and judged as a purpose is | CU-C4 |
| `runFormPredictionConformance` | changed | refused: ${scenario.name} | CU-C5 |
| `runFormPredictionConformance` | added | a widget added ${scenario.name} | CU-C5 |
| `runImageFieldConformance` | added | a push button reads the fact from its widgets' press, as Acrobat decides it | CU-C5 |
| `runImageFieldConformance` | added | the fact and the picture are two facts: a logo holds one and takes none | CU-C5 |
| `runImageFieldConformance` | added | a create writes the script on every widget, and it survives a save | CU-C5 |
| `runImageFieldConformance` | added | an update makes a button an image field, and one already is no change | CU-C5 |
| `runImageFieldConformance` | added | false takes the script off where the press is exactly it, and leaves any other action alone | CU-C5 |
| `runImageFieldConformance` | added | it follows the image: putting one in and taking it out leaves the fact | CU-C5 |
| `runImageFieldConformance` | added | true is refused while a widget's press runs another action, which is never overwritten | CU-C5 |
| `runImageFieldConformance` | added | a button with no widget has nowhere to keep it | CU-C5 |
| `runImageFieldConformance` | added | one write has one author for each press: the fact beside a press action is refused | CU-C5 |
| `runImageFieldConformance` | added | it goes on a push button only, as true or false | CU-C5 |
| `runImageFieldConformance` | added | it takes form design and no right to write scripts, which the script itself still takes | CU-C5 |
| `runImageFieldConformance` | added | a widget added to an image field gets the script too, and to a button none | CU-C5 |
| `runImageFieldConformance` | added | it is one change: an undo takes the script off again, and its undo puts it back | CU-C5 |
| `runImageFieldConformance` | added | an update expects the fact, and an undo that can no longer hold leaves it alone | CU-C5 |
| `runImageFieldConformance` | added | a copy is an image field too, with or without the right to write scripts | CU-C5 |
| `runImageFieldConformance` | added | an export carries the fact, and an import makes an image field without the right to write scripts | CU-C5 |
| `runImageFieldConformance` | added | a field a signature locked keeps what it has, and an open one is written | CU-C5 |
| `runImageFieldConformance` | added | on a field a signature covers and leaves open, it is judged as any change of the design | CU-C5 |

## Plugin lines the generator never runs

`scripts/cu-c3/gaps.py` over the regenerated `vectors/coverage.json`
(`/workspaces/logs/CU-C3/coverage-gaps.txt`): lines upstream added in `cda9e82a4..2011f746d` that no
plugin vector executes, with the upstream commits that last touched them. These need generator cases
before a Rust replay can hold them; CU-C6 owns them.

```
# 561 uncovered lines that cda9e82a4..2011f746d added, in 33 files
## core/main (44)
- packages/core/main/src/clock.ts: lines 65-67 (3; ae9ad789f)
- packages/core/main/src/mirror.ts: lines 346,350-356,423-426,463-480,514-518,580-582 (38; 5198b9e90 f12678421)
- packages/core/main/src/permissions.ts: lines 47 (1; ae9ad789f)
- packages/core/main/src/testing.ts: lines 534,625 (2; ae9ad789f)
## plugin/annotation (16)
- packages/plugin/annotation/src/read/view.ts: lines 161-165 (5; 23f6a421f)
- packages/plugin/annotation/src/tools/ghost.ts: lines 229-238 (10; 82ee9d2fc)
- packages/plugin/annotation/src/write/stamps.ts: lines 223 (1; 23f6a421f)
## plugin/form (434)
- packages/plugin/form/src/model.ts: lines 458-460,549-552,648-650 (10; 8eb4e7fd7 9e0bad622 b6bad435e)
- packages/plugin/form/src/read/fields.ts: lines 130,205-207 (4; dedc7c971)
- packages/plugin/form/src/read/fill-items.ts: lines 243-245,423,437 (5; 1da74c405 97cd22802 9e0bad622 ae9ad789f)
- packages/plugin/form/src/read/settings.ts: lines 199-200 (2; ae9ad789f)
- packages/plugin/form/src/read/value-checks.ts: lines 43,67-75,83-87,91-94,98-138,141-165 (85; 077bc4105 2cb58e9e2 8eb4e7fd7 9d0084c8f dedc7c971)
- packages/plugin/form/src/scripting/controller.ts: lines 568,612-677 (67; 8eb4e7fd7 dedc7c971)
- packages/plugin/form/src/services/design.ts: lines 35-39 (5; 23f6a421f)
- packages/plugin/form/src/services/groups.ts: lines 121-122,131-132,190,198-200,232,255-256 (11; ae9ad789f fb6a80a0f)
- packages/plugin/form/src/services/looks.ts: lines 156-158,162-167 (9; ae9ad789f)
- packages/plugin/form/src/services/purposes.ts: lines 46-48,51,95,99-106 (13; ae9ad789f)
- packages/plugin/form/src/services/scripting.ts: lines 76-96 (21; 2cb58e9e2)
- packages/plugin/form/src/sync/predict.ts: lines 140-147,191,359 (10; 1da74c405 9e0bad622)
- packages/plugin/form/src/tools/definitions.ts: lines 267-281,297-321 (40; 97cd22802 9e0bad622 ae9ad789f)
- packages/plugin/form/src/tools/handlers.ts: lines 107,130-139,236-237,239 (14; 1da74c405 9e0bad622 ae9ad789f b6bad435e)
- packages/plugin/form/src/write/cancelled.ts: lines 10-13 (4; 9e0bad622)
- packages/plugin/form/src/write/fields.ts: lines 128-129,411-412,433-437,442-449 (17; ae9ad789f b6bad435e fb6a80a0f)
- packages/plugin/form/src/write/fill.ts: lines 227,233-237,242-255 (20; 8eb4e7fd7 ae9ad789f)
- packages/plugin/form/src/write/groups.ts: lines 44-50 (7; ae9ad789f fb6a80a0f)
- packages/plugin/form/src/write/images.ts: lines 26-58 (33; 1da74c405 9e0bad622)
- packages/plugin/form/src/write/lending.ts: lines 157,177-180 (5; 23f6a421f ae9ad789f)
- packages/plugin/form/src/write/own-format.ts: lines 40-44,68-93 (31; 8eb4e7fd7 ae9ad789f)
- packages/plugin/form/src/write/prefill.ts: lines 32-52 (21; 9e0bad622 ae9ad789f dedc7c971)
## plugin/signature (67)
- packages/plugin/signature/src/tools/armed-mark.ts: lines 25-31,103-106,113-121 (20; 82ee9d2fc 91655c3e1)
- packages/plugin/signature/src/tools/mark-place.ts: lines 19-22,30-53 (28; 82ee9d2fc)
- packages/plugin/signature/src/write/fill.ts: lines 70-78 (9; 1da74c405)
- packages/plugin/signature/src/write/place.ts: lines 103-112 (10; 1da74c405 9e0bad622)
## unloaded files upstream touched (3)
- packages/core/annotation/src/types.ts
- packages/plugin/commands/src/standard.ts
- packages/plugin/form/src/state.ts
```
