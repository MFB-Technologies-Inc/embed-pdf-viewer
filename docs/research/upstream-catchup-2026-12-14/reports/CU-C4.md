# CU-C4: the canonical export and #1239's non-sync engine changes

All 10 CU-C4 tests from the work order have Rust passes, Review Focus 3 has a test for each side,
and the 12-07 vectors still pass: 34 of 36 engine `:check` scripts, as at CU-C3, and
`replay:check` replays all 16,178 cases. `cargo test --workspace` passes 3,894 and fails 1, the
same `wire_contract.rs` case CU-C3 left to CU-C6. `cargo clippy --workspace --all-targets -- -D
warnings` is clean. No new Rust-only divergence.

## Commits

On `research/catchup-2026-12-14-plugins`, container worktree `/workspaces/wt/CU-C4`, after
`f1f70cbc4`.

| Commit | Summary |
|---|---|
| `8135b101f` | `test(epdf-engine): popup links, undo across peers and the create authority (#1235, #1239)` |
| `b542731bd` | `fix(epdf-engine): undo guards leave out the last editor, popup links restore alone (#1235, #1239)` |
| `0737ce802` | `fix(epdf-engine): annotations.create takes its authority, a popup's open edits its note (#1235, #1239)` |
| `216347cf7` | `fix(epdf-engine): exact attribution leaves an empty author alone (#1239)` |
| `82eba8a3e` | `test(epdf-engine): name the peer edit type in undo_peers for clippy` |
| `989de1ccc` | `docs(research): CU-C4 check scripts for the 2026-12-14 catch-up` |
| the commit that adds this file | CU-C4 report, decisions and results |

## What was ported

The canonical export takes `skip_metadata_strings` as its fourth Rust argument (the C call's
sixth), `crates/pdfium/src/capture.rs:193-202`, and replaces `5e5197cc7`'s `NULL`. Every caller
passes `"UpdatedBy"`, as upstream's `canonicalDict` does: `features/changes/objects.rs:178`,
`repeat.rs:424` and `:613`, `pages.rs:528` (through `IGNORED_METADATA_STRINGS`), and the test
helper `tests/form_apply.rs:111`. `grep -rn export_dict_canonical crates` shows no call on the old
signature (Review Focus 2's check).

`undoComparison.ts` is `crates/epdf-engine/src/features/changes/undo_comparison.rs`, with
`IGNORED_ANNOTATION_KEYS` (`modifiedBy`) and `IGNORED_METADATA_STRINGS` kept as one pair so they
cannot drift, and a unit test that says so. `popupLinks.ts` is `features/changes/popup_links.rs`;
`PendingCapture` carries its `popup_link` (`objects.rs`), and `ChangeRecord.ts`'s `PopupLink` is in
`record.rs`. A popup's revert puts back only the note's `/Popup` and the `/Open` it shares, so the
note's last editor is not rewound.

On the write side, `annotations.create` reads a required `authority` in place of the optional
`actor` and joins `AUTHORITY_KINDS` (`crates/epdf-engine/src/host.rs:183`). A new popup that
changes its note's `/Open` is checked as an update of the note and stamps the note's last editor
(`syncNoteOpen`); an open or close on update stamps it too (`writeLinkedOpen`).
`writeExactAttribution` and `applyEmbedMetadataExactly` are ported as `write_exact_attribution`
(`features/annotation/write/create.rs`), and `216347cf7` makes it skip an empty author as
`writeAnnotationAuthor` does
(`packages/engine/services/src/features/annotations/internal/write/writeAnnotationBase.ts:102`).
The wire vector's `annotations.create` line is rewritten alone, by `scripts/cu-c4/wire-create.mts`.

## Tests, RED and GREEN

RED is the four test files at `8135b101f`, before the fixes (`/workspaces/logs/CU-C4/red-*.log`).
GREEN is the full run `a2` at `989de1ccc` (`/workspaces/logs/CU-C4/a2/cargo.log`). The table is
[`../results/CU-C4-cases.tsv`](../results/CU-C4-cases.tsv), written by `scripts/cu-c4/cases.py`.

| Upstream case (`5c27704b47`) | Rust test | RED | GREEN |
|---|---|---|---|
| `runAnnotationAttributionConformance.ts:403` | `annotation_attribution.rs` `a_new_popup_can_change_the_open_flag_only_on_an_editable_note` | fails | passes |
| `runChangeConformance.ts:1249` (changed) | `undo_popups.rs` `an_edited_annotation_from_the_file_comes_back_with_its_edits` | passes | passes |
| `runChangeConformance.ts:1287` | `undo_popups.rs` `a_popup_comes_back_linked_to_its_note_when_the_note_is_as_the_delete_left_it` | passes | passes |
| `runChangeConformance.ts:1302` | `undo_popups.rs` `a_popup_links_back_to_its_note_after_an_edit_to_the_note_is_undone` | passes | passes |
| `runChangeConformance.ts:1313` | `undo_popups.rs` `a_hidden_field_becomes_visible_after_undoing_its_widget_color_and_then_its_display` | passes | passes |
| `runChangeConformance.ts:1329` | `undo_popups.rs` `the_undo_of_a_popup_delete_is_skipped_when_its_note_changed_since` | fails | passes |
| `runChangeConformance.ts:1358` | `undo_popups.rs` `the_redo_of_a_popups_create_is_skipped_when_its_note_changed_since` | fails | passes |
| `runChangeConformance.ts:1466` | `undo_popups.rs` `redo_deletes_a_restored_page_after_a_second_edit_to_its_note_is_undone` | passes | passes |
| `annotation-import.test.ts:373` (through the `withNote()` helper) | `one_create.rs` `one_create_loads_no_page_for_any_kind` | passes | passes |
| `annotation-import.test.ts:404` (through the helper), holding half | `one_create.rs` `one_create_that_holds_links_a_popup_to_the_note` | passes | passes |
| `annotation-import.test.ts:424` (changed), holding half | `one_create.rs` `a_reply_to_an_inline_note_links_to_it_under_the_name_it_had` | passes | passes |
| `page-residency-host.test.ts:142` (changed) | `page_residency.rs` `reads_and_writes_that_leave_content_alone_keep_the_page_parsed` | not run | passes |
| `worker-protocol.ts:550-551`, `authority` required | `one_create.rs` `a_create_without_an_authority_is_refused_as_malformed` | fails | passes |
| the same, grants and identity | `one_create.rs` `a_create_is_checked_against_its_authoritys_grants_and_stamped_with_its_identity` | fails | passes |
| Review Focus 3, applies | `undo_peers.rs` `an_undo_whose_annotation_differs_only_in_its_last_editor_still_applies` | fails | passes |
| Review Focus 3, refused (peer edit, or its date alone) | `undo_peers.rs` `an_undo_whose_annotation_a_peer_edited_is_refused` | passes | passes |
| Review Focus 3, refused (a reply under it) | `undo_peers.rs` `an_undo_of_a_create_that_still_has_a_reply_under_it_is_refused` | passes | passes |

Six cases failed at RED and pass now. The other ten already held at `f1f70cbc4`: the Rust engine
already refused an undo over a real edit, and already linked a popup back in the simple cases, and already got the widget and page cases
(`:1313`, `:1466`) right.
They are ports, not regressions guarded by a fix, and a later change that breaks them will show.
`page_residency.rs`'s case only gained `authority` in its request; the old host ignored the field,
so it says nothing at RED, and the authority tests above carry the RED for that change. Review
Focus 3's refusing side needs no sync: `undo_peers.rs` makes the peer's write on the session's
document between two of its changes, as a sync apply would land it, so it did not wait for CU-C6.

## Checks

In the container, `CARGO_TARGET_DIR=/workspaces/target`, PDFium linux-x64 `4e1acb1cf`, through
`heavy-build.sh`, `scripts/cu-c4/after.sh a2` at `989de1ccc`. Logs in `/workspaces/logs/CU-C4/a2/`.

| Check | CU-C3 (`a2fb9a575`) | Now (`989de1ccc`) |
|---|---|---|
| `cargo test --workspace --no-fail-fast` | 3,877 passed, 1 failed, 2 ignored | 3,894 passed, 1 failed, 2 ignored |
| engine `:check` scripts | 34 of 36: `operations:check`, `wire:check` fail | 34 of 36: the same two, the same messages |
| plugin `vectors:check`, `coverage:check`, `test:harness`, `typecheck` | 2 of 4 (CU-C3-D2) | 2 of 4, the same two |
| plugin `replay:check` | 125 files, 16,178 cases | 125 files, 16,178 cases |
| `cargo clippy --workspace --all-targets -- -D warnings` | not run | clean |

The 17 more passing tests are the 16 in the four new test files and the unit test in
`undo_comparison.rs`. The one failure is `crates/epdf-engine/tests/wire_contract.rs`
`every_kind_states_the_effect_its_interface_does`, which counts the four `sync.*` kinds (CU-C6).
`operations:check` and `wire:check` still stop on those four kinds
(`generate-wire-vectors.ts:81`, "expected 96 request kinds, the union has 100"), byte for byte as
in run `a1`. No vector was left changed (`a2/vectors-left.txt` is empty).

The first full run, `a1` at `0737ce802`, failed clippy once: `clippy::type_complexity` at
`crates/epdf-engine/tests/undo_peers.rs:172`, code this job added; `82eba8a3e` names the type. The
only other clippy output is the unused `uniffi` dependency of `epdf-uniffi-bindgen-cs`, a manifest
warning present since CU-C0. `a1` also failed `crates/epdf-ffi/tests/kernel_thread.rs`
`a_timer_set_after_an_idle_gap_waits_its_full_delay` ("fired after 49.467333ms"), a timing test in
a crate this job does not touch; it passed in `a2`.

## Fix round 1

The task review found one Important and four Minors; the controller had the Important and Minors
1 to 3 fixed, and Minor 4 stays as recorded.

| Commit | Summary |
|---|---|
| `a34a693e6` | `test(epdf-engine): the redo of a popup create that opened its note (#1239)` |
| `a0eb49333` | `fix(epdf-engine): an undone popup create guards its note as restore_parent leaves it` |
| `794b0b60b` | `fix(epdf-engine): a popup link restore reports a refused key removal` |
| `890e08fda` | `test(epdf-engine): a permitted popup opens its note and stamps its creator` |

Important 1. Undoing a popup's create runs `write_delete`, which takes the note's guard, and only
then `restore_parent` puts the note's `/Open` back (CU-C4-D5). When the create had opened the note,
the guard no longer matched and every redo was skipped. `undo_popups.rs`
`the_redo_of_a_popups_create_that_opened_its_note_applies_when_nothing_changed_since` is the
`:1358` case with `"open": true`; it failed at `a34a693e6` (`/workspaces/logs/CU-C4/f1-red.log`,
the restore came back `"skipped"`) and passes at `a0eb49333`, which takes the guard again after
`restore_parent` (`objects::retake_after`).
(Both since removed: see CU-C4-D5 in [`../decisions.md`](../decisions.md).)

Minor 1. `restore_popup_link` (`crates/epdf-engine/src/features/changes/popup_links.rs:79`, `:89`)
now needs `Ok(true)` from `remove_key`, as `popupLinks.ts` throws on a `false`. No test makes
PDFium refuse the call (CU-C4-D3's missing seam), so this has no RED.

Minor 2. `annotation_attribution.rs`
`a_new_popup_that_opens_an_editable_note_stamps_its_creator_on_the_note`: Bob, with
`annotations:update:all`, opens Alice's note through a new popup, and the note reads
`modifiedBy` `"bob"` and `userId` `"alice"`. It passes on the code already there
(`crates/epdf-engine/src/features/annotation/write/create.rs:447-457`), so it has no RED.

Minor 3. `one_create.rs`'s `with_note` says why it opens `hello_world.pdf`: upstream's
`withNote()` opens `fixtures.authoring`, which `annotation-import.test.ts:28` resolves to
`fixtures/hello_world.pdf`.

GREEN, `scripts/cu-c4/fix1.sh f1g2` through `heavy-build.sh`: the `epdf-engine` unit tests 620
passed, `annotation_attribution` 2, `one_create` 5, `undo_peers` 3, `undo_popups` 8, none failed;
`cargo clippy -p epdf-engine --all-targets -- -D warnings` and `cargo fmt -p epdf-engine --check`
exit 0. The full `after.sh` run was not repeated for this round.

## Decisions

CU-C4-D1 to CU-C4-D5 are in [`../decisions.md`](../decisions.md). None is a new Rust-only
divergence. D5 records one the fork already had.

## State for CU-C5

Branch tip `989de1ccc` plus this record's commit, in `/workspaces/wt/CU-C4`. Scripts:
`scripts/cu-c4/after.sh` (full check, `replay:check` included), `ct.sh` (targeted cargo),
`cases.py` (the table above), `wire-create.mts` (the one wire line).
