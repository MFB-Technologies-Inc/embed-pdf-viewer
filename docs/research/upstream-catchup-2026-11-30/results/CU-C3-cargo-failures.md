# CU-C3: failing `cargo test` cases after the regeneration

Head `74a01d772`, `cargo test --workspace --no-fail-fast` in the container
(`/workspaces/logs/CU-C3/after/cargo.log`): 3,656 passed, 48 failed, 2 ignored, in 13 crates
(`after/cargo-by-crate.tsv`, `after/cargo-by-crate.summary`). A replay stops at a case's first
difference, so the cause named here is the first one; a case can hide more behind it. The
per-file counts of first differences are in `after/replay-causes.txt`
(`scripts/cu-c3/replay-causes.py`), every case in `after/replay-cases.tsv`.

Most plugin failures share three first differences, each a member the TypeScript state gained:
`ghostIn` (the annotation plugin's state, `null` when no armed ghost sits in a box; #1170 `23f6a421f`
and #1180 `82ee9d2fc`), `designAssignment` in place of `designGroup` (the form plugin's state; #1166
`ae9ad789f`, #1171 `fb6a80a0f`), and `assignment` on every form row. Each is a member of every
traced state, so it fails the case at step 1 before anything else is compared.

## Engine (`epdf-engine`, 12 tests, CU-C4 unless marked)

| Test file | Test | Cases | First difference | Cause | Job |
|---|---|---|---|---|---|
| `tests/change_ops.rs` | `a_field_anyone_fills_in` | 15 of 17 | `/fields/0/forAnyone: only in Rust`, `assignment` missing | #1166 `assignment`; the cases still send `forAnyone` (CU-C3-D2) | CU-C4 |
| `tests/change_ops.rs` | `a_fields_purpose_and_format` | 25 of 25 | `forAnyone` only in Rust, `assignment` missing | #1166 | CU-C4 |
| `tests/change_ops.rs` | `a_mark_turns_with_its_widget` | 2 of 2 | same | #1166 | CU-C4 |
| `tests/change_ops.rs` | `a_new_field_is_in_no_group_unless_named` | 9 of 9 | same | #1166 | CU-C4 |
| `tests/change_ops.rs` | `a_push_button_holds_a_picture` | 18 of 19 | same; push buttons also read `takesImage` | #1166, #1177 | CU-C4, then CU-C5 |
| `tests/change_ops.rs` | `a_signature_mark_is_an_image_or_a_pdf_or_none` | 8 of 8 | same | #1166 | CU-C4 |
| `tests/change_ops.rs` | `every_change_kind_has_the_version_it_arrived_in` | | `anyoneFieldsSince` is `null` (gone from `changes/kinds.json`) | #1166, #1173: `FIELD_ASSIGNMENT_SINCE`, `FIELD_PLACEHOLDER_SINCE` (CU-C3-D1) | CU-C4 |
| `tests/change_ops.rs` | `forms_copy` | 7 of 9 | same as `a_fields_purpose_and_format` | #1166 | CU-C4 |
| `tests/form_apply.rs` | `every_change_agrees_with_the_typescript_engine` | | `single-value-applies`: field row | #1166, #1168 (`lockedBy`), #1173 (`placeholder`) | CU-C4 |
| `tests/form_field.rs` | `a_structural_write_leaves_what_the_typescript_engine_left` | | `create-text-bare`: field row | same | CU-C4 |
| `tests/form_reader.rs` | `the_snapshot_agrees_with_the_typescript_engine` | | `families`: field row, and `takesImage` on the push button | same, #1177 | CU-C4, then CU-C5 |
| `tests/form_write.rs` | `a_written_field_reads_back_as_the_typescript_engines_did` | | `text-value`: field row | same | CU-C4 |

The five `change_ops` failures of the start state (object numbers one higher in Rust) are gone
from the first differences: the vectors, recorded on runtime `a0b1daa34`, now name the numbers Rust
gives (CU-C3-D3).

## Plugin crates (36 tests, CU-C6)

| Crate | Test | Vector | Cases | First differences | Cause |
|---|---|---|---|---|---|
| `epdf-annotation-core` | `props_match_the_typescript` | `core/annotation-props.json` | 6 of 532 | `actions.activate.root` member order: `subtype` now after `destination` or `uri` | #1177 (`packages/engine/core/src/dto/PdfAction.ts`, `PdfLinkTarget.ts`) |
| `epdf-annotation-core` | `update_matches_the_typescript` | `core/annotation-update.json` | 2 of 115 | same | #1177 |
| `epdf-annotation-core` | `view_matches_the_typescript` | `core/annotation-view.json` | 12 of 31 | page item member order: `blend` now last, after `raster` | #1176 (`a64df3c13`, `packages/core/annotation/src/view.ts`) |
| `epdf-plugin-actions` | `script_matches_the_typescript` | `plugins/actions-script.json` | 1 of 32 | host lens lacks `createScratchScriptRealm` | #1181 (D-3) |
| `epdf-plugin-annotation` | 9 scenario tests (`api`, `comments`, `crud`, `grouping`, `hover`, `hydration`, `markup`, `reconciliation`, `tools`) | `plugins/annotation-*.json` | 157 of 158 | state lacks `ghostIn` | #1170, #1180 |
| `epdf-plugin-annotation` | `pure_functions_match_the_typescript` | `plugins/annotation-pure.json` | 5 of 153 | `initialAnnotationState` lacks `ghostIn` | #1170 |
| `epdf-plugin-annotation` | `repository_functions_match_the_typescript` | `plugins/annotation-repository.json` | 3 of 690 | `actions.activate.root` member order | #1177 |
| `epdf-plugin-attachment` | `attachment_matches_the_typescript` | `plugins/attachment.json` | 8 of 20 | `ghostIn` (5); a callback `@@settled` where Rust calls `@@turn` (3) | #1170; the callback order is `packages/core/main/src/mirror.ts` (#1179), inferred: the attachment plugin's TS did not change |
| `epdf-plugin-commands` | `the_command_lists_match_the_typescript` | `plugins/commands/lists.json` | 2 of 11 | `ghostIn`; the list gains `annotation:disarm-stamp` | #1180 (`75da9497e`) |
| `epdf-plugin-form` | `actions_integration_matches_the_typescript` | `plugins/form-actions.json` | 13 of 13 | `designAssignment` (11), `ghostIn` (2) | #1166, #1171 |
| `epdf-plugin-form` | `core_functions_match_the_typescript` | `plugins/form-core.json` | 37 of 104 | `assignment` on returned rows (28), `imageBox` on `widgetAt` (5), `designAssignment` (1), `hasMark` (1) | #1166; #1178 (`1da74c405`, `9e0bad622`); `dedc7c971` |
| `epdf-plugin-form` | `core_lifecycle_matches_the_typescript` | `plugins/form-core-lifecycle.json` | 3 of 3 | `designAssignment` | #1166 |
| `epdf-plugin-form` | `design_matches_the_typescript` | `plugins/form-design.json` | 33 of 33 | `designAssignment` (19), `ghostIn` (14) | #1166, #1170 |
| `epdf-plugin-form` | `fill_matches_the_typescript` | `plugins/form-fill.json` | 31 of 31 | `designAssignment` | #1166 |
| `epdf-plugin-form` | `groups_and_controls_match_the_typescript` | `plugins/form-groups.json` | 14 of 14 | `designAssignment` (10), `ghostIn` (4) | #1166 |
| `epdf-plugin-form` | `scripting_matches_the_typescript` | `plugins/form-scripting.json` | 11 of 46 | `designAssignment` (10), `ghostIn` (1) | #1166 |
| `epdf-plugin-link` | `scenarios_match_the_typescript` | `plugins/link.json` | 5 of 29 | `ghostIn` | #1170 |
| `epdf-plugin-measurement` | `scenarios_match_the_typescript` | `plugins/measurement.json` | 19 of 19 | `ghostIn` | #1170 |
| `epdf-plugin-outline` | `outline_matches_the_typescript` | `plugins/outline.json` | 2 of 20 | a callback `@@settled` where Rust calls `@@turn` | #1179, inferred as for attachment |
| `epdf-plugin-redaction` | `scenarios_match_the_typescript` | `plugins/redaction.json` | 25 of 25 | `ghostIn` | #1170 |
| `epdf-plugin-signature` | 5 tests in `tests/behavior.rs` | `plugins/signature.json` cases | | `ghostIn` | #1170 |
| `epdf-plugin-signature` | `the_plugin_matches_the_typescript` | `plugins/signature.json` | 9 of 47 | `ghostIn` (8), `designAssignment` (1) | #1170, #1166 |
| `epdf-plugin-stamp` | `placement_matches_the_typescript` | `plugins/stamp-placement.json` | 21 of 22 | `ghostIn`; behind it, the annotation defaults gain `form-image` | #1170, #1178 |
| `epdf-plugin-stamp` | `the_current_surface_matches_the_typescript` | `plugins/stamp-api.json` | 3 of 22 | same | #1170, #1178 |

`replay:check` (`after/plugconf.replay:check.log`) reports the same: 422 cases in 31 vector files.
