# CU-C4 decisions

Decisions made while porting #1190, #1191 and runtime#139 into `epdf-engine`. None is a Rust-only
divergence.

## CU-C4-D1. The work is on CU-C2's worktree

Decision: CU-C4 commits in `/workspaces/wt/CU-C2`, which has `research/catchup-2026-12-01-plugins`
checked out at `a73d9d4af` and installed, rather than in a new `/workspaces/wt/CU-C4`.
Reason: the branch is checked out there already; a second worktree of it is refused by git, and a
detached one would need its own install and a branch move to bring the commits back.
Cost: none for the code. The worktree's name no longer says which job last used it.
Reverse: none needed.

## CU-C4-D2. `has_values_list` is a form-model read

Decision: the safe wrapper is `pdfium::FormField::has_values_list` in `crates/pdfium/src/form.rs`,
not `Document::has_field_values_list` in `form_write.rs` as CU-C3's work order put it.
Reason: `EPDFForm_HasFieldValuesList` takes a form model and a field index, like every other read
`FormField` wraps; the snapshot reads it beside `widget_is_checked`.
Cost: none.
Reverse: move the method; no caller outside `snapshot.rs`.

## CU-C4-D3. The vector records the upstream runner, not a transcription

Decision: `recordFormRepeat` (`tooling/engine-conformance/src/generate-change-vectors.ts`) runs
`runFormRepeatConformance.ts` itself against the recording engine, as `recordFormPrediction` does,
with a small `expect` of its own (`toBe`, `toEqual`, `toMatchObject`, `toHaveLength`, `toContain`,
`rejects.toMatchObject`). Each document a test opens is a case with its own `fixtureHex` (20 cases
from 17 tests), each exchange a step with the events a change published, and a save's bytes are
replaced by what the runner reads of them: each array object's refs and the missing ones, and each
`/Opt` list (`savedFactsOf`). `tests/change_ops.rs` reads a case's fixture and compares a save the
same way (`saved_facts_of`).
Reason: the runner opens eight different PDFs, checks saved files and events, and its tests depend
on numbers it reserves; a hand transcription as `field-locks.json` does would have to restate all
of it, and could drift from the runner. The saved bytes carry a fresh `/ID` and date each run, so
the raw bytes made `changes:check` fail.
Cost: the vector is 1.1 MB, with a fixture per case. A save is held to the facts the runner reads,
not to its bytes; a Rust save that differs elsewhere passes.
Reverse: drop `FORM_REPEAT_GROUP` and transcribe the tests as `Case` steps.

## CU-C4-D4. A repeat as fields reads each field back twice

Decision: as fields, the repeat writes through `create_planned_copies` (the old `forms.copy` loop,
factored out), whose `f::create_field` reads each new field back; upstream's
`FormMutator.writeField` skips that read and reads every field once at the end. The answers are
the same. A `PERF` note marks the site (`18edb375c`).
Reason: the copy loop is held by `form-copy.json`; changing `create_field`'s answer is a wider edit
than this job needs.
Cost: N extra form-model builds for N pages.
Reverse: a `create_field` that answers the object number and widgets only.

## CU-C4-D5. The plugin cross-check fixtures are left for CU-C6

Decision: `crates/plugins/form/tests/engine_cross_check.rs` is not changed. Its 3 tests now fail:
their checkbox and radio fixtures (lines 87, 94, 101) have no `hasValuesList`, the engine reads such
a row as `false` (`withValuesList`), and the plugin's copy passes the row through as it came.
Reason: the controller ruled that plugin crates are CU-C6's; an attempt to add the member to the
fixtures was refused under that ruling.
Cost: `cargo test --workspace` has 3 failures CU-C3 did not, until the fixtures change. The fix is
`"hasValuesList": false` on those three fixtures, as upstream's plugin fixtures have it
(`packages/plugin/form/test/predict.test.ts:70`).
Reverse: add the member in CU-C6, or here if the controller allows it.
