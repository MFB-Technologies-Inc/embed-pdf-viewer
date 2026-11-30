# CU-C4: assignment, placeholder and field locks

#1166, #1171, #1173, #1168 and the engine half of #1180 are in `epdf-engine`. A field row carries
`assignment` (`group`, `anyone`, `unassigned`) in place of `forAnyone`, `lockedBy` and
`placeholder`; storage is still `/GroupID` and `/ForAnyone`, with `/Placeholder` beside them in
`/EMBD_Metadata`. All 12 `epdf-engine` failures CU-C3 listed pass, and `epdf-engine` has none
(1,680 passed). `cargo test --workspace` goes from CU-C3's 3,656 passed and 48 failed to 3,687
passed and 38 failed; the 2 of those 38 this job caused, in `epdf-plugin-form`'s `tests/ffi.rs`,
pass after `cfbada03b`, which leaves the 36 plugin-crate failures CU-C3 handed to CU-C6. No new
divergence. Decisions are in [`../decisions/CU-C4.md`](../decisions/CU-C4.md).

## Commits

On `research/catchup-2026-11-30-c4` from `b77432d9a`, made in container `embed-pdf-catchup1130`,
worktree `/workspaces/wt/CU-C4`.

| Commit | Summary |
|---|---|
| `f8de132ad` | Engine: `FieldAssignment` (`features/forms/assignment.rs`, replacing `anyone.rs`), `placeholder.rs`, `lockedBy` through `DocumentSession::field_locks`, auth and change authority on the assignment, undo of the assignment whole, copy, export and import, `FIELD_ASSIGNMENT_SINCE` and `FIELD_PLACEHOLDER_SINCE`, the `takesImage` read (CU-C4-D1) |
| `5d782f34b` | Change generator: the `af:*` group sends `assignment` (CU-C3-D2), new `field-placeholder.json` and `field-locks.json`; `tests/field_placeholder.rs`, `tests/field_locks.rs` |
| `cd603948b` | `epdf-viewer-host`: `allowsField` reads the assignment and refuses a locked field by name |
| `d5aab5890` | `epdf-plugin-form`: prediction of `assignment`, `placeholder`, `lockedBy` and a new push button's `takesImage`; the FFI's `for_anyone` translated (CU-C4-D3) |
| `f8d2532b0` | Generator: the placeholder tokens typed without a cast |
| `cfbada03b` | `epdf-plugin-form` `tests/ffi.rs`: the mocked engine rows and sent ops in the assignment's shape |
| the commit that adds this file | Report, decisions, ledger, `scripts/cu-c4/` |

## Work order items

1. Done (`f8de132ad`). `FieldAssignment` is one enum, used by the field row, the drafts and
   patches (`group_id` and `assignment` as `Patch<Value>`, so `null` beside an assignment is
   refused as `assignmentAfter` refuses it), `auth::scope::check_field_action_for`,
   `SessionAuthority`, `ChangeAuthority::require_field_assignment` (`authorizeFieldAssignment`)
   and the signing's default lock. The auth crate's own `FieldAssignment { group_id, for_anyone }`
   is gone. `epdf-viewer-host` and the form plugin follow in `cd603948b` and `d5aab5890`.
2. Done. `/Placeholder` is read as a purpose is (`is_field_placeholder`), written by create and
   update with form design alone, refused on a locked field, kept by copy, export and import, and
   undone by value.
3. Done. `lockedBy` names `{ signatureIndex, source }` whatever the policy (CU-C4-D2);
   `field_lock_refusing` is in `features/signature/protection.rs` and
   `SessionAuthority::field_lock_refusing`; `NativeSecurity::allows_field` answers no for a fill
   under `protect` and a signing under any policy.
4. Done. `kinds.rs` has `FIELD_ASSIGNMENT_SINCE` and `FIELD_PLACEHOLDER_SINCE`, both `3.5`.
5. Done (`5d782f34b`). Every test of the three runners has a Rust pass; where each lives is
   CU-C4-D4. The unit tests of `assignment.test.ts`, `placeholder.test.ts`, `fields.test.ts`,
   `schema.test.ts` and the assignment and placeholder tests of `formTransfer.test.ts` are ported.
   The `takesImage` cases of `formTransfer.test.ts` and `formCopy.test.ts` are CU-C5's.
6. Done for the form plugin's transcription of `predict.ts` (`crates/plugins/form/src/engine.rs`,
   CU-C4-D6). Its state (`designAssignment`) and vectors stay with CU-C6: `form-core.json` goes
   from 37 to 34 first differences.

## Vectors

`scripts/cu-c4/regen-engine2x.sh` ran every engine generator group twice: identical logs, every
group `ok`, identical sha256 lists over 72 files (`3f760fbf` both runs), no file changed against
the commits. Against `b77432d9a`, `changes/anyone-fields.json` was rewritten (18 cases, from 17)
and `changes/field-placeholder.json` (11) and `changes/field-locks.json` (2) are new; no plugin
generator changed, so the plugin vectors were not regenerated. What each recorded step answered is
`scripts/cu-c4/outcomes.py` over the three files: the refusals are the ones the runners expect
(`InvalidArg` for the eight `af:n*` misuses and every `ph:r*` placeholder, `Forbidden` for the
designer's `af:m1` to `af:m5`, `ChangeConflict` for `af:e1`, `ph:e1`, `ph:e2`,
`ProtectedDocument` for `fl:f1`).

## Tests

All in the container, `CARGO_TARGET_DIR=/workspaces/target`.

| Check | CU-C3 (`74a01d772`) | Now (`f8d2532b0`, then `cfbada03b`) |
|---|---|---|
| `cargo test --workspace --no-fail-fast` | 3,656 passed, 48 failed, 2 ignored | 3,687 passed, 38 failed, 2 ignored; 36 after `cfbada03b` |
| `epdf-engine` | 12 failed | 1,680 passed, 0 failed |
| `epdf-viewer-host` | 0 failed | 234 passed, 0 failed |
| engine `:check` scripts | 36 of 36 | 36 of 36 (`engconf.all` `27a10bbd`, as at CU-C3) |
| plugin `vectors:check`, `coverage:check`, `test:harness`, `typecheck` | 4 of 4 | 4 of 4 |
| plugin `replay:check` | 422 cases in 31 files | 419 cases in 31 files (`form-core.json` 37 to 34) |
| `tooling/engine-conformance` `typecheck` | 2 `TS2352` | the same 2 |

`scripts/cu-c4/compare-failures.py` over the two `cargo-by-crate.tsv`: 12 fixed (all
`epdf-engine`), 2 new (`epdf-plugin-form` `a_create_and_a_patch_send_for_anyone_and_a_placement_its_layout`
and `a_field_reads_for_anyone_a_push_button_its_picture_and_a_widget_its_layout`, the FFI tests'
mocked engine still speaking `forAnyone`), fixed by `cfbada03b`: `cargo test -p epdf-plugin-form
--features uniffi --test ffi` passes 27 of 27. The full workspace was not rerun after it.

## Evidence

Logs in `/workspaces/logs/CU-C4/` in the container. Hashes are sha256, first 8 hex digits.

| Check | Command | Exit | Log | sha256 |
|---|---|---|---|---|
| Regen x2 | `regen-engine2x.sh /workspaces/wt/CU-C4 regen1` | 0 | `regen1/determinism.log` | `ba4032fc` |
| Engine runs | | | `regen1/engregen-run{1,2}.sha` | `3f760fbf`, `3f760fbf` |
| After suite | `after.sh /workspaces/wt/CU-C4 after` | 0 (script) | `after/cargo.log`, `after/cargo.summary` | `ef0c5c12`, `fd6c8565` |
| Failures by crate | (in `after.sh`) | | `after/cargo-by-crate.tsv` | `1a6644bc` |
| Engine `:check` | (in `after.sh`) | | `after/engconf.all` | `27a10bbd` |
| Plugin checks | (in `after.sh`) | | `after/plugconf.all` | `09dd3f6f` |
| `replay:check` | (in `after.sh`) | 1 | `after/plugconf.replay:check.log` | `b654da99` |
| Generator typecheck | `pnpm -s run typecheck` in `tooling/engine-conformance` | 2 | `engconf-typecheck.log` | |

## Known gaps

- `allowsField` after a signing in the same session, and under `'permit'`, have no Rust test
  (CU-C4-D4).
- Until CU-C8, the form FFI's `for_anyone: Some(false)` on a field in a group takes it out of the
  group (CU-C4-D3). `crates/epdf-web/tests/picture_buttons.rs` and the Swift, Kotlin and .NET
  tests still name `forAnyone`; they pass or are not run here.
- Every `takesImage` write is CU-C5's; this job reads it only (CU-C4-D1).
- `DocumentSession::field_locks` is the only lock cache; `read_at` and friends read `None` when a
  caller passes none, without an error.
- TS `turbo run test` and the plugin evidence tests were not rerun: no file under `packages/`
  changed.
