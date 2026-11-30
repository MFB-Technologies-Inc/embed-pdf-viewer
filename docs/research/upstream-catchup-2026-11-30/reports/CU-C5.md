# CU-C5: image fields and undo appearance

#1177 is in `epdf-engine`: a push button's `takesImage` is written by a create, an update and
`addWidget` as Acrobat's import-icon script, refused as upstream refuses it, undone in one step,
expected by `expect`, and carried by a copy and an import without the right to write scripts.
`actionReadOf` and `widgetActionsAfter` are ported beside the action writes. The image-field
runner is 17 change-vector cases and 5 Rust tests, the whole prediction runner is a 183-case
vector, and #1184's five round trips and #1185's test are Rust round trips that compare what each
page draws. `epdf-engine` passes 1,703 tests and fails none (1,680 at CU-C4). `cargo test
--workspace` has 3,712 passed and 36 failed, the same 36 plugin-crate failures CU-C4 handed to
CU-C6. Both engine regenerations are byte-identical. No new divergence. Decisions are in
[`../decisions/CU-C5.md`](../decisions/CU-C5.md).

## Commits

On `research/catchup-2026-11-30-c5` from `d2dc42009`, made in container `embed-pdf-catchup1130`,
worktree `/workspaces/wt/CU-C5`.

| Commit | Summary |
|---|---|
| `6d674ca32` | `cargo fmt` over 10 files CU-C4 left unformatted (CU-C5-D7) |
| `b03d9b345` | `action_read_of`, `widget_actions_after` in `features/actions/write.rs`, with the `actionRead.test.ts` cases (CU-C5-D2) |
| `bf826edfd` | `features/forms/takes_image.rs` (`takesImage.ts`); the press read and `write_widget_press` in `button_image.rs`; `takesImage` on drafts and patches, create, update and `addWidget` in `field.rs`; `canTakeImage` and the fact among a field's properties in `changes/fields.rs`; `fieldOfRows`, the press as the fact in placements and drafts, and bundle completion in `transfer/` |
| `22c0bf18e` | Generator: `image-fields.json` (17 cases), `form-prediction.json` (183 cases, CU-C5-D1); `change_ops.rs` replays both; `tests/image_fields.rs` (5 tests) |
| `2e92bdcc8` | `tests/undo_looks.rs`: #1184's round trips and #1185's test (CU-C5-D5) |
| `23cbdad60` | Generator: the recorded runner's engine typed as the core's, so `typecheck` reports only its 2 known `TS2352` |
| the commit that adds this file | Report, decisions, ledger, `scripts/cu-c5/` |

## Work order items

1. Done (`bf826edfd`). `takes_image_write_of` refuses the fact on another kind and any value but
   `true` or `false`, `null` included, with `InvalidArg` naming `takesImage`;
   `assert_takes_image_draft` refuses it beside a placement's `activate` or `mouseUp` and `true`
   with no widget; `assert_takes_image` refuses `true` while a press runs another action or a
   widget is on no page, before anything is written. `true` writes the script as `/A` on each free
   widget, `false` empties the event that holds it, and a widget added to an image field gets it
   unless its placement names a press. The fact takes form design and no script right, since the
   rights check reads the draft's own actions. Copy and import read the fact from the rows
   (`field_of_rows`); without the right to write scripts the press travels as the create's
   `takesImage` and the import-icon script is no drop. The 18 runner tests are covered as
   CU-C5-D4 says.
2. Done in the engine (`b03d9b345`); the prediction itself is the plugins' (CU-C5-D2, CU-C5-D3).
   `form-prediction.json` records every row of the runner, the added "a widget added" rows and the
   changed "refused" rows among them, and the Rust engine answers all 183 cases as the TypeScript
   engine did.
3. Done (`2e92bdcc8`). Both tests also pass on the code from before this job (red run below): the
   runtime pinned at `571ae44f4` and the existing undo already bring the old streams back.
4. Nothing to do in the engine: the prediction vector replays the engine's own action reads, and
   they match member for member. `actionReadOf`'s member order in a plugin's predicted rows is
   CU-C6's (its item 4).

## Plugin follow-ups for CU-C6b

None of these were touched here. In `crates/plugins/form/src/engine.rs`: `form_field_of_draft`
should check `takesImage` (`takesImageWriteOf`, `assertTakesImageDraft`) and place an image
field's widgets with `imageFieldWidgetActions`; `form_field_after` should apply `withTakesImage`
(each widget's press patched by `pressWriteOf` and read by `widgetActionsAfter`); the
`updateWidget` and `addWidget` predictions should end in `withFactOfRows`; `is_import_icon_script`
at `engine.rs:1281` takes U+0085, which JavaScript's `\s` doesn't (CU-C5-D6); and
`engine/format.rs` `script_tree_of` should read as `actionReadOf` does. In
`crates/plugins/annotation-core/src/engine/resolve.rs`, `read_value_of` needs the `actions` case
(`widgetActionsAfter`), which the form plugin's `widget_after_patch` reaches through
`apply_annotation_patch`. The outline and annotation-core `action_tree_of` copies should match
`actionReadOf`. `changes/form-prediction.json` can hold the plugin's prediction: each case's reads
before and after its write are recorded there. The form FFI's `takes_image` on
`FormFieldDetail::Pushbutton`, the create input and the patch stay CU-C8's.

## Vectors

`scripts/cu-c5/regen-engine2x.sh` ran every engine generator group twice from `23cbdad60`:
identical logs, every group `ok`, identical sha256 lists over 74 files (`ebd25ee2` both runs), no
file changed against the commits. Against `d2dc42009` the two new files are the only change:
`changes/image-fields.json` and `changes/form-prediction.json` (1,884,507 bytes, 183 cases, the
forms service's made-up op ids fixed as `pred-op-<n>`). No plugin generator changed, so the plugin
vectors were not regenerated. `scripts/cu-c5/outcomes.py` over `image-fields.json` gives the
refusals the runner expects: `InvalidArg` for the five busy presses both ways, `half`, the widgetless
button's update and create, the eight draft clashes and the ten kind and value misuses; `Forbidden` for the filler's
change; `ChangeConflict` for `if:e1`. The designer's scripted create and the filler's two verb
updates are refused on the main thread and record no exchange.

## Tests

All in the container, `CARGO_TARGET_DIR=/workspaces/target`.

| Check | CU-C4 (`cfbada03b`) | Now (`23cbdad60`) |
|---|---|---|
| `cargo test --workspace --no-fail-fast` | 3,687 passed, 38 failed (36 after `cfbada03b`), 2 ignored | 3,712 passed, 36 failed, 2 ignored |
| `epdf-engine` | 1,680 passed, 0 failed | 1,703 passed, 0 failed |
| `epdf-viewer-host` | 234 passed | 234 passed |
| engine `:check` scripts | 36 of 36 | 36 of 36 (`engconf.all` `27a10bbd`, unchanged) |
| plugin `vectors:check`, `coverage:check`, `test:harness`, `typecheck` | 4 of 4 | 4 of 4 |
| plugin `replay:check` | 419 cases in 31 files | 419 cases in 31 files, the same files and counts |
| `tooling/engine-conformance` `typecheck` | 2 `TS2352` | the same 2 |

`scripts/cu-c5/compare-failures.py` over CU-C4's and this job's `cargo-by-crate.tsv`: 2 fixed (the
`epdf-plugin-form` FFI tests `cfbada03b` fixed after CU-C4's run), none new; the 36 are in 12 plugin
crates, none outside them. Clippy (`cargo +1.100.0 clippy -p epdf-engine --all-targets`) is clean.

Red run (`scripts/cu-c5/red.sh d2dc42009 23cbdad60 red`): on the code from before this job,
`a_push_button_takes_an_image` and `a_form_write_reads_back_as_the_prediction_has_it` fail with the
other 15 `change_ops` tests passing, all 5 `image_fields` tests fail, and both `undo_looks` tests
pass (CU-C5-D5).

## Evidence

Logs in `/workspaces/logs/CU-C5/` in the container. Hashes are sha256, first 8 hex digits.

| Check | Command | Exit | Log | sha256 |
|---|---|---|---|---|
| Regen x2 | `regen-engine2x.sh /workspaces/wt/CU-C5 regen1` | 0 | `regen1/determinism.log` | `e52d3d50` |
| Engine runs | | | `regen1/engregen-run{1,2}.sha` | `ebd25ee2`, `ebd25ee2` |
| Red run | `red.sh d2dc42009 23cbdad60 red` | 0 (script) | `red/summary.txt` | `16551442` |
| After suite | `after.sh /workspaces/wt/CU-C5 after` | 0 (script) | `after/cargo.log`, `after/cargo.summary` | `7e4c2e07`, `9cea58a7` |
| Failures by crate | (in `after.sh`) | | `after/cargo-by-crate.tsv` | `a23470d0` |
| Engine `:check` | (in `after.sh`) | | `after/engconf.all` | `27a10bbd` |
| Plugin checks | (in `after.sh`) | | `after/plugconf.all` | `09dd3f6f` |
| `replay:check` | (in `after.sh`) | 1 | `after/plugconf.replay:check.log` | `1534e3f9` |

## Known gaps

- The plugins predict no `takesImage` write and no widget action as a read gives it; the list is
  above.
- Only #1184's five new round trips compare looks in Rust; the older round trips compare facts
  (CU-C5-D5).
- `rustfmt` and `clippy` ran on toolchain 1.100.0: the pinned 1.100.1 lacks both components in the
  container.
- TS `turbo run test` and the plugin evidence tests were not rerun: no file under `packages/`
  changed.
