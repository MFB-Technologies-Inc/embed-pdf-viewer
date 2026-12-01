# CU-C4: `forms.repeat`

#1190, #1191 and runtime#139 are in `epdf-engine`: `hasValuesList` on checkbox and radio rows,
the `forms.repeat` op in both modes with its plan and refusals, `addWidgets` with the `/Opt` value,
and the exact undo and redo that `forms.addWidget` now shares. All 11 `epdf-engine` failures CU-C3
listed pass, and `epdf-engine` has none. Every one
of the 17 `runFormRepeatConformance.ts` tests has a Rust pass through the new
`changes/form-repeat.json` (20 cases, a case per document a test opens), and the `forms.repeat`
round trip passes in `tests/undo_looks.rs`. `cargo test --workspace` goes from CU-C3's 3,751 passed
and 22 failed to 3,769 passed and 14 failed: 11 fixed, 3 new. The 3 new ones are in
`epdf-plugin-form`'s `tests/engine_cross_check.rs`, whose checkbox and radio fixtures have no
`hasValuesList`; the fix is a test fixture in a plugin crate, which this job may not touch
(CU-C4-D5). No new divergence. Decisions are in [`../decisions/CU-C4.md`](../decisions/CU-C4.md).

## Commits

On `research/catchup-2026-12-01-plugins` from `a73d9d4af`, made in container
`embed-pdf-catchup1201`, worktree `/workspaces/wt/CU-C2` (CU-C4-D1).

| Commit | Summary |
|---|---|
| `bbd75275e` | `hasValuesList` on checkbox and radio rows, read through `pdfium::FormField::has_values_list` (`EPDFForm_HasFieldValuesList`, CU-C4-D2); an older side's row reads `false` |
| `d9a999fbc` | `kinds.rs`: `apiVersion` `3.5`, `forms.repeat` since `3.5` |
| `6f6c564e8` | `features/forms/toggles.rs`: `addedToggleStates`, `addedWidgetChecked`, with `addedToggleStates.test.ts` ported |
| `2ff5ec06c` | `features/forms/field.rs`: `addWidgets` (every place checked first, flags per place, the toggle value into `/Opt` through `attach_widget`, `radiosInUnison`, new widgets checked where the field shows their value), `deleteFields` |
| `516ebd66b` | The op and item, `transfer/plan_form_repeat.rs` (`formRepeat.ts`, `planFormRepeat.ts`), `changes/repeat.rs` (`repeatField`, `addedWidgetsBack`, `repeatFieldsBack`), the steps `widgets.added` and `fields.repeat`, `forms.addWidget` on the new step, widget guards on a field remove, a restore that checks names above and below, events, the page-space boundary |
| `5853ecb8e` | Generator: `recordFormRepeat` writes `changes/form-repeat.json` (CU-C4-D3) |
| `137ce7d84` | `tests/change_ops.rs` replays it (per-case fixture, saves compared by what the runner reads); `tests/undo_looks.rs` has the round trip |
| `18edb375c` | A `PERF` note on the per-field read back a repeat as fields pays (CU-C4-D4) |
| the commit that adds this file | Report, decisions, ledger, `scripts/cu-c4/after.sh` |

## Work order items

1. Done (`516ebd66b`). `ChangeOp::FormsRepeat` (`pages` is `all` or at least one `PageRef`),
   `ChangeItem::FormsRepeat` with `undone`, `wrote()` by `meta.changedFields`, run from
   `applier.rs`, stripped by `host.rs`, measured in `page_space/boundary.rs`.
2. Done (`d9a999fbc`).
3. Done (`516ebd66b`). `plan_form_repeat` ports `templateOf`, `formRepeatRefusalOf`,
   `formRepeatDefaultOf`, `formRepeatPlaceOf`, `formRepeatScopeOf` and the limits; the plan reads
   only the repeated field's widget rows, as `FormRepeater.read` does. Each create is checked with
   `checked_field_draft`, which now takes an optional `item` (a repeat's refusal names none).
4. Done (`2ff5ec06c`, `516ebd66b`). Both modes; a merged field splits on the first new widget; as
   fields, the copy path's create loop is now `create_planned_copies`, shared by `forms.copy`. The
   add-widget path passes the toggle value to `attach_widget`, which writes it into `/Opt` when the
   field keeps one.
5. Done in the engine (`bbd75275e`, `6f6c564e8`). The form plugin's own copy of
   `formFieldOfDraft` (`crates/plugins/form/src/sync/predict.rs`) and `FormFieldDetail` in
   `crates/plugins/form/src/ffi.rs` are CU-C6's and CU-C7's.
6. Done (`516ebd66b`). `a_push_button_takes_an_image` and `a_push_button_holds_a_picture` pass. The
   undo detaches each widget from the field's list wherever the file keeps it, removes the page
   entries highest first after promoting inline ones, puts a split field back where its widget
   stands now with `move_annotations_raw`, and is left alone when the field dictionary, a made
   widget, or the field's list of widgets changed since.
7. Done (`516ebd66b`). As boxes one `forms.widgetAdded` or `forms.widgetRemoved`; as fields a
   `forms.created` or `forms.deleted` per field; none when no page got anything.
8. Done (`5853ecb8e`, `137ce7d84`). The cases are the upstream runner itself, recorded (CU-C3's
   work order allowed either form; CU-C4-D3 says why this one).

The 31 regenerated change cases CU-C3 listed all pass in `change_ops.rs`: `form-prediction` 21,
`form-copy` 6, `field-placeholder`, `field-purpose-format`, `image-fields`, `picture-buttons` 1
each, and `kinds.json`. All belonged to #1190; none is left for another job.

## Vectors

`pnpm run changes` writes one new file, `changes/form-repeat.json` (20 cases, 243 steps). The other
17 change files and `kinds.json` stayed `ok`. A first recording differed run to run only in the
saved bytes (the `document.saveBuffer` answers carry a fresh `/ID` and date each save); with the
saves recorded as the facts the runner reads, two runs give the same file (sha256 `2d5fe5bd`) and
`changes:check` passes. No plugin generator changed, and the plugin `vectors:check` passes, so the
plugin vectors were not regenerated. A negative control (one result member, one saved array and one
event type changed in a copy of the file) fails the replay at each.

## Tests

All in the container, `CARGO_TARGET_DIR=/workspaces/target`, through
[`../scripts/cu-c4/after.sh`](../scripts/cu-c4/after.sh) at `137ce7d84`.

| Check | CU-C3 (`e5758ffbe`) | Now (`137ce7d84`) |
|---|---|---|
| `cargo test --workspace --no-fail-fast` | 3,751 passed, 22 failed, 2 ignored | 3,769 passed, 14 failed, 2 ignored |
| `epdf-engine` | 11 failed | 0 failed |
| `epdf-plugin-form` | 0 failed | 3 failed (`engine_cross_check`, CU-C4-D5) |
| engine `:check` scripts | 36 of 36 | 36 of 36 (`engconf.all` `27a10bbd`, as at CU-C3) |
| plugin `vectors:check`, `coverage:check`, `test:harness`, `typecheck` | 4 of 4 | 4 of 4 (`plugconf.all` `09dd3f6f`) |
| plugin `replay:check` | 48 cases in 9 files | the same 48 (`replay-cases.tsv` `fa55388b`, unchanged) |
| `cargo +1.100.0 clippy -p epdf-engine --all-targets` | not run | no warnings |

The 11 still failing are CU-C3's plugin failures for CU-C6, unchanged. The 3 new ones fail on
`hasValuesList: false` the engine's read adds to a fixture that lacks it.

## Evidence

Logs in `/workspaces/logs/CU-C4/after/` in the container. Hashes are sha256, first 8.

| Check | Log | sha256 |
|---|---|---|
| Cargo | `cargo.log`, `cargo-by-crate.tsv` | `2c69a482`, `10a09336` |
| Engine `:check` | `engconf.all` | `27a10bbd` |
| Plugin checks | `plugconf.all` | `09dd3f6f` |
| `replay:check` | `plugconf.replay:check.log`, `replay-cases.tsv` | `36628977`, `fa55388b` |
| `form-repeat.json` | `tooling/engine-conformance/vectors/changes/form-repeat.json` | `2d5fe5bd` |

## Known gaps

- `epdf-plugin-form` `engine_cross_check`: 3 failures until its checkbox and radio fixtures carry
  `hasValuesList: false` (CU-C4-D5).
- The form plugin's prediction (`formFieldOfDraft`) still builds a new checkbox or radio without
  `hasValuesList`; no plugin vector reaches it yet. CU-C6.
- A repeat as fields reads each new field back twice (CU-C4-D4).
- `rust-coverage:check` was not run.

## Fix round 1

After review, on the controller's ruling. `2e75bddf0` gives the three checkbox and radio fixtures
of `crates/plugins/form/tests/engine_cross_check.rs` `hasValuesList: false`, which settles
CU-C4-D5. `397f16ab8` adds `3.5` to the generator's `VERSIONS`, so `kinds.json` asks about the
current version too; two runs of `pnpm run changes` gave the same `kinds.json` (sha256 `7fd9cff1`),
`changes:check` passes, and `every_change_kind_has_the_version_it_arrived_in` passes.
`b444bda8e` has `link_item` take whether the add was undone in place of a type name, and renames
`repeat.rs`'s `toggles_of` to `widget_toggles_of`. `cargo test --workspace --no-fail-fast` at
`b444bda8e`: 3,772 passed, 11 failed, 2 ignored, the 11 being CU-C3's plugin failures for CU-C6
(`/workspaces/logs/CU-C4/fix1-cargo.log`).

## State for CU-C5

Branch `research/catchup-2026-12-01-plugins` in `/workspaces/wt/CU-C2`, tip the commit that adds
this file. Brought to the host as `/workspaces/bundles/CU-C4.bundle`.
