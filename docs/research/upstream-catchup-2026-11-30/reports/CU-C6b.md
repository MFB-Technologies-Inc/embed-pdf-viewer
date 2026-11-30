# CU-C6b: the form and signature plugin layer

The form and signature crates now follow upstream `2011f746d` for #1166 to #1183 and #1181's
realm, and `cargo test --workspace` has no failure: 3,759 passed, 0 failed, 2 ignored, from the
27 failures CU-C6a left (12 of them `epdf-engine`'s, which CU-C4 had already fixed on its own
branch). The plugin vectors regenerate byte-identical twice over 129 files, and `vectors:check`,
`coverage:check`, `test:harness`, `typecheck` and `replay:check` (125 files, 16,109 cases) pass.
The engine `:check` scripts pass 36 of 36. The evidence tests are back to the 2 known failures,
771 of 773. CU-C5 is merged. No new divergence, and nothing is waiting on the user. Decisions are
in [`../decisions/CU-C6b.md`](../decisions/CU-C6b.md).

## Commits

On `research/catchup-2026-11-30-c6b`, from `d2dc42009`, in container `embed-pdf-catchup1130`,
worktree `/workspaces/wt/CU-C6b`, `CARGO_TARGET_DIR=/workspaces/target-c6a`.

| Commit | Summary |
|---|---|
| `719c5e3a2` | Merge of `research/catchup-2026-11-30-c6a` (`3a6bd0407`); the ledger conflict only |
| `952ab2590` | Kernel: `ctx.clock.today()` (CU-C6b-D1) and `DocumentSecurity::field_rights()` (CU-C6b-D2), answered by the fake, the native host and `epdf-web` |
| `fe1d5d0af` | Actions: `can_create_scratch_script_realm()` (CU-C6b-D3) |
| `457a99acf` | Form: the plugin layer of #1166 to #1183 and `validateValues` in a scratch realm |
| `f83512959` | Signature: the armed mark's preview and fill in an image field, `placeMark` into one |
| `47c46ece6` | Generator: `form-purposes.ts` (16 cases), an image-field armed-mark case; the scenario clock's `today()` |
| `8d2015f1f` | CU-C5's follow-ups: `widgetActionsAfter` in annotation-core, JavaScript white space in the import-icon matcher, `actionReadOf`'s member order |
| `eadf0ac4f`, `cd6555317` | Prettier over the new suite cases; `coverage.json` regenerated |
| `9b817c02d` | Merge of `research/catchup-2026-11-30-c5` (`7e82fa230`); the ledger conflict only |
| `57097027f` | annotation-core reads `undefined` with its own helper, so it builds for wasm32 |
| `f90c6432c` | FFI settings keep their vocabulary until CU-C8; FFI and viewer-host tests speak the assignment (CU-C6b-D6) |
| `889d1d9b6` | Evidence archives re-pinned, the catch-up's additions recorded (CU-C6b-D7) |
| the commit that adds this file | Report, decisions, ledger, `scripts/cu-c6b/` |

## What was ported

The form plugin (`crates/plugins/form`) follows each changed TypeScript file. `model.rs` has the
design assignment in place of the design group, `isSigningDate`, `asksForValue`, `takesAnyone`,
`isImageField`, `holdsMark`, `shownTextOf` and `withTakesImageRead`, `hasMark` on page widgets and
`imageBox` on a hit. `services/groups.rs` has `tintOf`, `anyoneLabel`, `canAssign` and
`assertMayAssign`; `services/rights.rs` keys its memo by assignment; `services/design.rs` lends by
the `form-design` tag and answers `getLayerMode`; `services/purposes.rs` is new (`listPurposes`,
labels, the signing-date hint, the prefill values). `read/fill_items.rs` dresses each box
(`yours`, `assignment`, `purpose`, `format`, `placeholder`, `placeholderAlign`, `hint`, the
`image` control), `read/settings.rs` offers the placeholder, assignment, purpose and format
settings, `read/fields.rs` gives `validate()` its `required` list, and `read/value_checks.rs` is
`validateValues`. `write/` gains `assign`, the create and update checks, `setButtonImage`,
`prefill`, a date field's own check (`own_format.rs`, in the fill path too) and `focusNext`'s
`required`. `tools/` has the `form-image` and seven `signer-` tools, the `tools` setting
(`resolveFormTools`) and the anyone rule for placing. `write/lending.rs` answers `paintOf` and
`toolPaintOf`. The scripting controller has `check` and gives a dropdown's format script the
option's label. `sync/predict.rs` and `engine.rs` predict `setButtonImage` and every `takesImage`
write.

The signature crate's armed mark (`tools/armed_mark.rs`, `tools/mark_place.rs`) hovers in the
field it goes into through `hover_ghost_in`, claims the cursor over a box that takes no mark, and
fills an image field through the form plugin's `set_button_image`; `placeMark` refuses a push
button that takes no image. The lock refusal in `canSign`, `canFill`, `sign` and `fillField`
comes through `allowsField` with the whole field, which CU-C6a's kernel and CU-C4's engine
already answer. The 10 form members CU-C3 named reach `core-wasm` through the harness list;
`capability-gaps.py` now finds no member missing that upstream added (`capability-gaps.txt`).

## Tests

| Check | Before (CU-C6a `3a6bd0407`) | Now (`889d1d9b6`) |
|---|---|---|
| `cargo test --workspace --no-fail-fast` | 3,686 passed, 28 failed, 2 ignored | 3,759 passed, 0 failed, 2 ignored |
| engine `:check` scripts | 36 of 36 | 36 of 36 (`engconf.all` `27a10bbd`, unchanged) |
| Plugin vectors twice | 128 files, identical | 129 files, identical (`7cc57319` both runs); no file changed against the commit |
| `coverage` twice | identical | identical (`f63ef1b6`) |
| `vectors:check`, `coverage:check`, `test:harness`, `typecheck` | 4 of 4 | 4 of 4 |
| `replay:check` | not run | passes: 125 files, 16,109 cases replayed |
| Plugin evidence tests | 745 of 771 (CU-C3) | 771 of 773, the 2 known `current-suites.test.ts` failures |
| `epdf-web` for `wasm32-unknown-unknown` (`cargo check`) | | builds |

The total is two tests more than CU-C3's 771 (the evidence files gained them through CU-C6a's merge); the two that fail are the same two.

## Evidence

Logs in `/workspaces/logs/CU-C6b/` in the container; scripts in
[`../scripts/cu-c6b/`](../scripts/cu-c6b/). Hashes are sha256, first 8.

| Check | Command | Exit | Log | sha256 |
|---|---|---|---|---|
| Regen x2, coverage x2, checks | `plugregen2x.sh /workspaces/wt/CU-C6b regen2` | 0 | `regen2/determinism.log` | `f1d7e5e8` |
| Final suite | `after.sh /workspaces/wt/CU-C6b final` | 0 | `final/cargo.log`, `final/cargo.summary` | `fbb5b6a4`, `709bf99d` |
| Plugin checks, `replay:check` | (in `after.sh`) | 0, 0 | `final/plugconf.all`, `final/plugconf.replay:check.log` | `cf0bfd16`, `a1b8361c` |
| Engine `:check` | (in `after.sh`) | 0 | `final/engconf.all` | `27a10bbd` |
| Evidence | `evrun.sh /workspaces/wt/CU-C6b final` | 0 | `ev-final/summary.txt` | `bc2809bc` |
| Re-pin steps | `srcpins.py`, `owners.py`, ten captures, `restamp.mts`, `chainpins.py`, `repin-loop.sh`, `additions.mjs` | 0 | `repin/*.log`, `repin/additions.json` | |
| Capability gaps | `cu-c3/capability-gaps.py /workspaces/wt/CU-C6b` | 0 | `capability-gaps.txt` | `9ae72572` |

## Left for CU-C8

CU-C6b-D9 lists the wrapper surface: the FFI's `assignment` (D-1), the new `FormHandle` calls,
the settings controls `field_settings` leaves out (CU-C6b-D6), the new settings and widget item
members, `WidgetHit.imageBox`, and CU-C6a's `RecordAccent.setting` and page item members.

## Known gaps

- `node_read_of` keeps a `submit-form` write's members as given (CU-C6b-D5).
- The Windows `GetLocalTime` path of `device_today()` was not built (CU-C6b-D1).
- `changes/form-prediction.json` (CU-C5) is not replayed through the plugin's prediction; the
  plugin vectors hold its prediction instead.
- `rustfmt` and `clippy` are not installed for the pinned 1.100.1 toolchain; `cargo +1.100.0 fmt`
  ran on every changed crate, and clippy did not run.
- TS `turbo run test` over `packages/**` was not run: no file under `packages/` changed.
