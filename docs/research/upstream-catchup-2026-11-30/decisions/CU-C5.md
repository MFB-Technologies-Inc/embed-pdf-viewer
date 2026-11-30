# CU-C5 decisions

Decisions made while porting #1177, #1185 and #1184's vectors into `epdf-engine`, on
`research/catchup-2026-11-30-c5` from `d2dc42009`. None adds a Rust-only divergence.

## CU-C5-D1. `form-prediction.json` records the prediction runner itself

Decision: `generate-change-vectors.ts` runs `runFormPredictionConformance` through a recording
runner (`recordFormPrediction`): each of its 183 tests runs in a document of its own (the runner's
`beforeAll` before it, `afterAll` after), its assertions included, and what crossed the worker
boundary while it ran is the test's one step. The op ids the forms service makes up (UUID v4) are
fixed as `pred-op-<n>` in order of appearance (`withFixedOpIds`). `change_ops.rs` replays it with
the same `replay_file` as every change vector.
Reason: the runner's cases are module-private, and copying their case tables into the generator
would drift from upstream. Running the runner keeps every row it has, the 1 added
and 1 changed row CU-C3 counted and the image-field rows inside the existing templates.
Cost: a 1.9 MB vector (1,884,507 bytes); the 183 cases include the runner's older rows, so a Rust engine change that
breaks any form prediction shows here; and the replay checks the engine's answers only. The
TypeScript prediction is checked once, at generation, where a disagreement stops the generator.
Reverse: drop `FORM_PREDICTION_GROUP` and the test `a_form_write_reads_back_as_the_prediction_has_it`.

## CU-C5-D2. `actionReadOf` and `widgetActionsAfter` live in `epdf-engine`, with no engine caller

Decision: `action_read_of` and `widget_actions_after` are in
`crates/epdf-engine/src/features/actions/write.rs`, typed, with the cases of
`core/test/actions/actionRead.test.ts` that need no schema or plugin. Nothing in the engine calls
them: upstream uses them only in predictions (`formFieldAfter`, `widgetAfterPatch`,
`readValueOf`, `scriptTreeOf`, `actionTreeOf`), which in Rust are the plugins' JSON
transcriptions.
Reason: `dto/PdfAction.ts` is engine core, and the plugin copies can be held to a typed reference
the way `crates/plugins/form/tests/engine_cross_check.rs` holds the form rules.
Cost: two public functions the engine itself never runs.
Reverse: delete them; the plugins keep their own.

## CU-C5-D3. The engine's `form_field_after` predicts no `takesImage`

Decision: as CU-C4-D6 decided for the assignment, `epdf-engine`'s `form_field_after` is left as
the half of an update the write uses. `withTakesImage`, `withFactOfRows` and the image field
placement in `formFieldOfDraft` are the form plugin's, listed for CU-C6b in the report.
Reason: `form_field_after` takes no widget rows, and nothing in the engine reads its prediction.
Cost: none in the engine.
Reverse: none needed.

## CU-C5-D4. The image-field runner is a vector where one session runs it, Rust tests where it hands on

Decision: `changes/image-fields.json` holds 17 cases for the runner's one-session tests (the rights
test split into a designer and a filler case, the copy test into its three sessions).
`crates/epdf-engine/tests/image_fields.rs` holds 5 tests: a create through a save, with the saved
widgets' `/A` checked as the runner checks it; the updates and their `false` through a save; the
export imported into the runner's `BLANK_PDF` with form design alone and with every right; and the
two signed-page tests. The signed page and the blank one travel as the vector's `fixtures`.
Reason: the split CU-C4-D4 and the 2026-11-27b run made for the same kind of runner.
Cost: the Rust tests compare Rust against the runner's expectations, not against a recorded
TypeScript answer.
Reverse: move cases between the vector and the Rust file.

## CU-C5-D5. #1184 and #1185 are Rust round trips, not vectors

Decision: `crates/epdf-engine/tests/undo_looks.rs` ports the five round trips #1184 added and
#1185's test, comparing each state as facts and appearance lines (`appearanceLines`, FNV-1a over
the unpadded pixels). The other round trips of `runChangeConformance.ts`, which #1184 also made
compare looks, keep the Rust ports they had.
Reason: a round trip compares the engine with itself, and the pixels of two PDFium builds (wasm
and native) are not expected to match, so a recorded raster would prove nothing.
Cost: both tests pass on the code before this job too (`red.sh`), since runtime `571ae44f4` and
the existing undo already restore the old streams; they hold the behaviour rather than prove a
change. The older round trips have no looks comparison in Rust.
Reverse: none needed.

## CU-C5-D6. The import-icon pattern names JavaScript's white space

Decision: `is_import_icon_script` spells out JavaScript's `\s` (tab, line feed, vertical tab, form
feed, carriage return, space, U+00A0, U+1680, U+2000 to U+200A, U+2028, U+2029, U+202F, U+205F,
U+3000, U+FEFF) in place of Rust's `\s`, which also takes U+0085.
Reason: `IMPORT_ICON_CALL` is a JavaScript regular expression; a script with U+0085 is no image
field upstream.
Cost: the form plugin's hand-written matcher (`crates/plugins/form/src/engine.rs:1281`) still
takes U+0085 through `char::is_whitespace`; listed for CU-C6b.
Reverse: none needed.

## CU-C5-D7. CU-C4's unformatted files get a commit of their own

Decision: `cargo +1.100.0 fmt -p epdf-engine` changed 10 files this job didn't otherwise touch;
they are committed alone in `6d674ca32`. The pinned toolchain 1.100.1 has no `rustfmt` or `clippy`
component in the container, so both ran on the installed 1.100.0.
Reason: keep the feature commits' diffs to their change.
Cost: one commit that CU-C6b's branch, from `d2dc42009`, will merge around if it formats the same
files.
Reverse: revert `6d674ca32`.
