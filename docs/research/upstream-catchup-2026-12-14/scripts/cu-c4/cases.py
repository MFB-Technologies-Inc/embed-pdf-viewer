#!/usr/bin/env python3
# CU-C4 (2026-12-14), new. usage: cases.py <red-log-dir> <green-cargo.log>
# Each ported case's Rust test, its result in the RED logs (red-*.log, at 8135b101f, tests before
# the fix) and in the full cargo run's log. Prints a TSV: upstream case, Rust test, RED, GREEN.
import re
import sys
from pathlib import Path

CASES = [
    ("runAnnotationAttributionConformance.ts:403", "annotation_attribution.rs", "a_new_popup_can_change_the_open_flag_only_on_an_editable_note"),
    ("runChangeConformance.ts:1249", "undo_popups.rs", "an_edited_annotation_from_the_file_comes_back_with_its_edits"),
    ("runChangeConformance.ts:1287", "undo_popups.rs", "a_popup_comes_back_linked_to_its_note_when_the_note_is_as_the_delete_left_it"),
    ("runChangeConformance.ts:1302", "undo_popups.rs", "a_popup_links_back_to_its_note_after_an_edit_to_the_note_is_undone"),
    ("runChangeConformance.ts:1313", "undo_popups.rs", "a_hidden_field_becomes_visible_after_undoing_its_widget_color_and_then_its_display"),
    ("runChangeConformance.ts:1329", "undo_popups.rs", "the_undo_of_a_popup_delete_is_skipped_when_its_note_changed_since"),
    ("runChangeConformance.ts:1358", "undo_popups.rs", "the_redo_of_a_popups_create_is_skipped_when_its_note_changed_since"),
    ("runChangeConformance.ts:1466", "undo_popups.rs", "redo_deletes_a_restored_page_after_a_second_edit_to_its_note_is_undone"),
    ("annotation-import.test.ts:373 (helper)", "one_create.rs", "one_create_loads_no_page_for_any_kind"),
    ("annotation-import.test.ts:424", "one_create.rs", "a_reply_to_an_inline_note_links_to_it_under_the_name_it_had"),
    ("annotation-import.test.ts:404 (helper)", "one_create.rs", "one_create_that_holds_links_a_popup_to_the_note"),
    ("page-residency-host.test.ts:142", "page_residency.rs", "reads_and_writes_that_leave_content_alone_keep_the_page_parsed"),
    ("worker-protocol.ts:550-551 (authority)", "one_create.rs", "a_create_without_an_authority_is_refused_as_malformed"),
    ("worker-protocol.ts:550-551 (authority)", "one_create.rs", "a_create_is_checked_against_its_authoritys_grants_and_stamped_with_its_identity"),
    ("Review Focus 3 (applies)", "undo_peers.rs", "an_undo_whose_annotation_differs_only_in_its_last_editor_still_applies"),
    ("Review Focus 3 (refused, peer edit)", "undo_peers.rs", "an_undo_whose_annotation_a_peer_edited_is_refused"),
    ("Review Focus 3 (refused, reply)", "undo_peers.rs", "an_undo_of_a_create_that_still_has_a_reply_under_it_is_refused"),
]


def results(text):
    out = {}
    for m in re.finditer(r"^test (\S+) \.\.\. (ok|FAILED|ignored)", text, re.M):
        name = m.group(1).split("::")[-1]
        out.setdefault(name, []).append(m.group(2))
    return out


red = {}
for log in sorted(Path(sys.argv[1]).glob("red-*.log")):
    for k, v in results(log.read_text(errors="replace")).items():
        red.setdefault(k, []).extend(v)
green = results(Path(sys.argv[2]).read_text(errors="replace"))
print("upstream\trust test\tRED\tGREEN")
for up, file, name in CASES:
    r = ",".join(red.get(name, ["not run"]))
    g = ",".join(green.get(name, ["missing"]))
    print(f"{up}\t{file}::{name}\t{r}\t{g}")
