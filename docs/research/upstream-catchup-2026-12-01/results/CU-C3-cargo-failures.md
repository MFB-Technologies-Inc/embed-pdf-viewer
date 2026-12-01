# CU-C3: failing `cargo test` cases at `e5758ffbe`

`cargo test --workspace --no-fail-fast` at `e5758ffbe` (the vectors regenerated for upstream
`7b7201308`): 3,751 passed, 22 failed, 2 ignored, in 5 crates. No Rust changed after `486f1a7b1`.
Source: `/workspaces/logs/CU-C3/after/cargo-by-crate.tsv` (`6c4977d3`) and `replay-cases.tsv`
(`fa55388b`) in the container. A replay reports a case's first difference only, so a count says
where a crate starts, not how much sits behind it. Job is the plan's job that owns the fix.

## `epdf-engine` (11)

| Test (`crates/epdf-engine/tests/`) | First difference | Cause | Upstream | Job |
|---|---|---|---|---|
| `change_ops.rs` `every_change_kind_has_the_version_it_arrived_in` | "the API version moved": `changes/kinds.json` says `apiVersion` `3.5` and lists `forms.repeat` at `3.5` | `crates/epdf-engine/src/features/changes/kinds.rs` has neither | #1190 (`packages/engine/core/src/wire/changeKinds.ts`) | CU-C4 |
| `change_ops.rs` `a_field_has_a_placeholder` | `a-create-names-a-placeholder-on-every-kind` step 1: `/result/field/hasValuesList` missing, expected `false` | checkbox and radio rows gain `hasValuesList` (`EPDFForm_HasFieldValuesList`) | #1190, runtime#139 | CU-C4 |
| `change_ops.rs` `a_fields_purpose_and_format` | `a-create-names-a-purpose-on-every-kind` step 1: same member | same | #1190 | CU-C4 |
| `change_ops.rs` `a_form_write_reads_back_as_the_prediction_has_it` | 21 of 183 cases, each `/result/field/hasValuesList` (or `fields[]`) missing | same | #1190 | CU-C4 |
| `change_ops.rs` `forms_copy` | 6 of 9 cases; `copy-a-text-field` step 1 `/fields/3/hasValuesList` missing | same | #1190 | CU-C4 |
| `change_ops.rs` `a_push_button_takes_an_image` | `it-is-one-change-an-undo-takes-the-script-off-again` step 10: an undone `forms.addWidget` reports `changedWidgets` `[7]` where TS reports `[7, 96, 94]` | the undo of an added widget is #1190's `addedWidgetsBack` (`packages/engine/services/src/features/changes/internal/formChanges.ts:447`), which reports every widget of the field it touches | #1190 | CU-C4 |
| `change_ops.rs` `a_push_button_holds_a_picture` | `undoing-the-added-place` step 3: "1 distinct made-up names, expected 0"; TS now answers `widgets: []` and names widget 93 where Rust names 87 | same undo path | #1190 | CU-C4 |
| `form_apply.rs` `every_change_agrees_with_the_typescript_engine` | `display-applies-to-every-family`: `hasValuesList` | as above | #1190 | CU-C4 |
| `form_field.rs` `a_structural_write_leaves_what_the_typescript_engine_left` | `create-checkbox-default-state`: `hasValuesList` | as above | #1190 | CU-C4 |
| `form_reader.rs` `the_snapshot_agrees_with_the_typescript_engine` | `families`: `hasValuesList` on fields 2 and the radio group | as above | #1190 | CU-C4 |
| `form_write.rs` `a_written_field_reads_back_as_the_typescript_engines_did` | `checkbox-off`: `hasValuesList` | as above | #1190 | CU-C4 |

## `epdf-annotation-core` (4), all `tests/conformance.rs`

| Test | Cases | First difference | Upstream | Job |
|---|---|---|---|---|
| `kinds_match_the_typescript` | 21 of 112 (`KINDS/table`, every `kindNamed/*`) | `$.returned.family.handleLayout` missing: a box family says how its handles lay out (`packages/core/annotation/src/shapes/family.ts`, `box.ts`, `text-box.ts`) | #1186 | CU-C6 |
| `hit_matches_the_typescript` | 1 of 17 (`hitCalls/page`) | a press on a small box's edge is handle `w` (`ew-resize`) where Rust says `nw` (`nwse-resize`): corner handles sit outside a small box (`hit.ts`, `rect.ts`) | #1186 | CU-C6 |
| `update_matches_the_typescript` | 8 of 115 (`runs/edit-*`, `removed-34-removed-mid-move`, `baked-39-baked-handle-flips`) | `session.draft.start` missing: a handle and a group draft keep the press point, and the handle moves by the pointer's travel (`update/edit.ts`, `pointAfterTravel`) | #1186 | CU-C6 |
| `measurement_model_matches_the_typescript` | 2 of 39 (`runs/2-caption-unselected-hit`, `runs/3-callout-page-no-slide`) | `session.draft.start` missing | #1186 | CU-C6 |

## `epdf-plugin-annotation` (3), all `tests/conformance.rs`

| Test | Cases | First difference | Upstream | Job |
|---|---|---|---|---|
| `api_matches_the_typescript` | 1 of 21 (`draft-changed-per-draft`) | step 4 `session.draft.start` missing | #1186, through `annotation-core` | CU-C6 |
| `reconciliation_matches_the_typescript` | 4 of 32 (`reconcile/created-mid-handle`, `create-failed-mid-handle`, `upsert-while-group`, `h3-mirror-disappearance-mid-handle`) | `session.draft.start` missing | #1186 | CU-C6 |
| `tools_match_the_typescript` | 5 of 39 | `armed-stamps`, `armed-stamp-ghost-in-a-box-and-disarm`, `armed-stamps-need-the-stamp-tag`: `outcome.returned.preview` missing (an armed stamp carries its preview bytes, read once, `write/stamps.ts`, `tools/ghost.ts`); `poly-and-callout-clicks`: `draft.start`; `page-box-of-an-offset-crop` step 5: `returned[1].at.x` is 110 where TS says 106, a handle placed by #1186's layout (`core/annotation/src/view.ts`, `plugin/annotation/src/read/chrome.ts`) | #1189, #1186 | CU-C6 |

## `epdf-plugin-signature` (3)

| Test | Cases | First difference | Upstream | Job |
|---|---|---|---|---|
| `tests/conformance.rs` `the_plugin_matches_the_typescript` | 5 of 48 (`fill-and-clear`, `the-sign-here-target`, `fill-an-asset-mark`, `place-by-mode-visual`, `an-armed-mark-goes-into-an-image-field`) | `fill-and-clear` panics "nothing pending as \"draw\"": the Rust plugin still calls `forms.setSignatureAppearance` where TS stages the op through `doc.apply` (`write/fill.ts`); the next three settle no `resolved`; the last has no `preview` (#1189) | #1187, #1189 | CU-C6 |
| `tests/behavior.rs` `a_refused_fill_and_a_failed_signer_clean_up` | `fill-and-clear` | the same panic | #1187 | CU-C6 |
| `tests/behavior.rs` `a_free_asset_placement_falls_back_to_the_stamp_plugin_and_settles` | `place-by-mode-visual` | step 4 `settled[0].resolved` missing, expected `{"status":"filled",…}` | #1187 | CU-C6 |

## `epdf-plugin-stamp` (1)

| Test | Cases | First difference | Upstream | Job |
|---|---|---|---|---|
| `tests/conformance.rs` `placement_matches_the_typescript` | 1 of 22 (`the-target-width-sizes-the-ghost-and-a-template-ghost-is-cached`) | step 5 `outcome.returned.preview` missing | #1189 | CU-C6 |

## Crates with no failure

`epdf-plugin-form` replays every form vector, `hasValuesList` included: the plugin passes engine rows
through as JSON. That is not coverage of #1190's or #1187's form half: no vector calls `repeat`,
`canRepeat`, `commitDraftTexts`, `setSigningDate` or `validateConfirmed`
([`../reports/CU-C3.md`](../reports/CU-C3.md), "Coverage gaps").
