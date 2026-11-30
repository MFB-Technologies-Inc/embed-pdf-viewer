# CU-C8 decisions: browser, Kotlin and .NET

Job CU-C8 of the 2026-11-30 catch-up. Ledger lines are in [`../decisions.md`](../decisions.md);
the results are in [`../reports/CU-C8.md`](../reports/CU-C8.md).

## CU-C8-D1. A worktree, a target dir and an amd64 container of the job's own; edits come in from a host worktree

Decision: the branch `research/catchup-2026-11-30-platforms` was made with `git worktree add -b` at
`3cad9f3a5` in `/workspaces/wt/CU-C8`. Arm64 cargo builds use `/workspaces/target-c8`, a `cp -a` of
`/workspaces/target-c6a`. Source edits were made in the detached host worktree
`.claude/worktrees/c8-edit` and copied in with `tar -m` as the container user
(`scripts/cu-c8/sync.sh`); `cargo fmt` output and the regenerated `PublicAPI.Unshipped.txt` came
back the other way (`pull.sh`). The Kotlin rows and the linux-x64 rows ran in `cu-c8-x64-1130`, a
`linux/amd64` container from `embedpdf-dev:20261127-94822b7a9e29` on the `embedpdf-catchup1130`
volume, because the arm64 image has no Android SDK or NDK. `kotlinc` 2.2.21 came from its GitHub
release and `jna-5.19.1.jar` from Maven Central into `/workspaces/tools`; the coroutines jar is the
one the image's SDK command-line tools carry.
Reason: the 2026-11-27 run's layout (its CU-C8-D1 and D3), with CU-C7 holding `/workspaces/target`.
Cost: one more target dir (24 GB at the copy) and an amd64 container until CU-C11.
Reverse: none needed.

## CU-C8-D2. The Android slices are built locally at runtime `571ae44f4`

Decision: `libembedpdf-runtime-android-arm64-571ae44f4.tar.gz` (sha256 `4bbf96f5...`) and
`android-x64` (`ac2360cd...`) were built in a temporary `linux/amd64` `debian:trixie` container
from the host runtime repo's `catchup/2026-11-30-runtime` with the fork's `build-target.sh` and
`package-target.sh` (`scripts/cu-c8/slices-setup.sh`, `slices.sh`), and kept in
`~/repos/embed-pdf-runtime-builds/c1130-571ae44f4/android/`. `scripts/cu-c8/libs-setup.sh`
unpacks them, and the linux-x64 archive the checkout pins (checked against its sha256), into the
checkout's `packages/engine/runtime/build/libpdfium`. The base worktree got the 2026-11-27 slices
at `9472117ed` and linux-x64 `7f399f838` the same way.
Reason: the fork's Android slices are not on any release until CU-C10 publishes `runtime-<sha>`.
Cost: the AAR and the emulator run on slices nobody else has; CU-C10 re-pins.
Reverse: none needed.

## CU-C8-D3. FFI names for upstream's new members

Decision: `listPurposes` is `purposes` and `getLayerMode` is `layer_mode`, after the handle's
`groups` and `design_group` (2026-11-27 CU-C8-D5); `getDesignAssignment` is `design_assignment`.
The plugin's `setButtonImage` (#1178) is `set_field_image`, because the FFI's `set_button_image`
already names the engine's verb for any push button (2026-11-27b CU-C7) and keeps its released
meaning. `design_group` and `set_design_group` stay beside the assignment pair, as upstream keeps
`getDesignGroup` and `setDesignGroup`; `DesignGroupChanged` gains `assignment`, as upstream's event
does. The layer mode is the enum `FormLayerMode` (`Fill`, `Design`, `Show`) and a placeholder's
alignment `FormPlaceholderAlign`. C# and Kotlin take the same names in their own casing
(`GetPurposesAsync`, `SetFieldImageAsync`, `purposes()`, `setFieldImage()`).
Reason: one naming rule across the handle, and no released method changes what it does.
Cost: `set_field_image` is a name upstream doesn't use; a reader looking for `setButtonImage` finds
the engine's verb first. The doc comments on both point at each other.
Reverse: rename before the first release that carries it (`0.0.0-swift.14`, `0.0.0-android.6`,
`0.0.0-dotnet.5`).

## CU-C8-D4. The assignment crosses as a three-case enum; a row without one reads as unassigned

Decision (D-1): `FormFieldAssignment` (`Group { group_id }`, `Anyone`, `Unassigned`) replaces
`for_anyone` on `FormField`, `FormCreateFieldInput` and `FormFieldPatch`, and is new on
`FormFillItem`, `DesignGroupChanged` and the settings panel's `Assignment` control; `group_id`
stays. CU-C4-D3's translation is removed. A write sends the assignment as given; the engine refuses
one beside `group_id` (`invalid-input`). A read of a row whose `assignment` is absent, `null`, or a
group without its id is `Unassigned`. The `ForAnyone` members are gone from
`PublicAPI.Unshipped.txt` with no shim; `FormPrefillSkipReason.ForAnyone` is upstream's
`'for-anyone'` skip reason, not the old field.
Reason: the plan's D-1; a read that never fails keeps a malformed row from failing a whole snapshot.
Cost: the source break D-1 accepts, for `0.0.0-swift.12` and `.13`, `0.0.0-android.4` and `.5`,
`rust-viewer-0.0.0-preview.9` and `.10` users. A malformed row's assignment is reported as nobody's
rather than as an error.
Reverse: none planned.

## CU-C8-D5. The settings controls are typed; the `tools` setting crosses as JSON

Decision: CU-C6b-D6's filter is gone. `FormSettingControl` gains `Assignment` and `Format`, and
`FormSettingProperty` is read by hand: a choice's `options` stay strings, an `Assignment` control's
options are `assignments: [FormFieldAssignment]`, a `Format` control has `format_kinds`,
`date_patterns` and `time_patterns`, and the placeholder control its `trimmed` and `max_length`.
`FormSettings` gains `tint_color`, `anyone_tint_color`, `placeholder`, `required` (in `fields`) and
`tools_json`; the patch takes each, with a clear for the nullable colors and `tools_json` for the
whole list (refused with `invalid-input` when it is no list).
Reason: `FormToolInput` carries a partial field draft and a widget appearance; typing them would
duplicate the draft the FFI already passes as JSON (`create_draft`).
Cost: `tools` is untyped on every native platform.
Reverse: type `FormToolInput` when a native app needs it.

## CU-C8-D6. New optional members of output records get uniffi defaults

Decision: `RecordAccent.setting` and `AnnotationRecord.placeholder` and `.outline` carry
`#[uniffi(default = None)]`, so a Kotlin or Swift caller that builds one (the `AnnotationInfo` round
trips, the tests' `RecordAccent(color, strength)`) keeps compiling. `RecordPlaceholder` and
`RecordOutline` are new `epdf-ffi` records. C#'s generated constructor puts the defaulted members
last, so `AnnotationInfo.ToRecord` passes them after `FieldsJson`; the public C# `RecordAccent`
takes `Setting` as an optional last parameter.
Reason: a source break in a record callers rarely build buys nothing.
Cost: C#'s argument order differs from the Rust declaration's.
Reverse: drop the defaults.

## CU-C8-D7. `epdf-capi` needs no code

Decision: no change to `crates/epdf-capi`.
Reason: it has seven fixed engine operations (`crates/epdf-capi/src/operations.rs:39-47`) and no form
or annotation plugin, so nothing this range added has a place there (as the 2026-11-27 CU-C8-D9).
Cost: none.
Reverse: none needed.

## CU-C8-D8. Ten form members get coverage rows; three plugin seams are excluded

Decision: `scripts/cu-c8/coverage-rows.py` adds the form plugin's `validate_values`,
`is_designing`, `get_layer_mode`, `can_assign`, `list_purposes`, `assign`,
`get_design_assignment`, `set_design_assignment`, `set_button_image` and `prefill` to the C#,
Kotlin and Swift manifests, the Swift rows `pending` CU-C9, and excludes the actions plugin's
`create_scratch_script_realm` and `can_create_scratch_script_realm` and the annotation plugin's
`hover_ghost_in` with the reason their siblings (`create_detached_script_realm`,
`get_image_ghost`) carry, and, after the merge of CU-C7, its `page_items_with_scenes`
(`81ce0a512`) beside `list_page_items`.
Reason: the Kotlin check holds its manifest to the Swift one's members, so every row lands in all
three; the seams are calls between plugins, not app surface.
Cost: `check-api-coverage.py --platform swift` still fails without `--allow-pending`, as it does at
`4fd07c5f4`, on the 7 members it already named there.
Reverse: none needed.

## CU-C8-D9. Three epdf-web tests follow the catch-up's rows

Decision: `crates/epdf-web/tests/picture_buttons.rs` sends the assignment (D-1) and its stub answers
`fieldRights` with `setGroup.all`, which a field for anyone now takes (#1171). `form_groups.rs`'s
two tests needed the `assignment` every engine row now carries and the design event's `assignment`;
CU-C7 made the same change (`11d2ab8fc`), and the merge `c7c9f500b` takes its version.
Reason: the three failed on `3cad9f3a5` for those reasons alone; the plugin is right by upstream.
Cost: none beyond the merge conflict, resolved to CU-C7's text.
Reverse: none needed.

## CU-C8-D10. `fmt` and `clippy` run on toolchain 1.100.0

Decision: `scripts/cu-c8/rust.sh` runs `cargo +1.100.0 fmt` and `cargo +1.100.0 clippy`.
Reason: the pinned 1.100.1 in the container has neither component (CU-C6b's known gap).
Cost: the lints are 1.100.0's.
Reverse: add the components to the image.

## CU-C8-D11. The .NET engine hash moves; the pin does not

Decision: `check-dotnet-engine.sh` on the Mac at `d5a4e55b0` exits 1: the pin names
`0.0.0-engine.1524e55c9d8cb1bf`, the tree hashes to `0.0.0-engine.b22fb3ccbd1eac5f`, which is
not on the feed. The pin is not changed. The container's run exits 69 (`gh` has no token).
Reason: re-pinning is CU-C10's, after the runtime is published.
Cost: the branch's .NET engine pin names an engine older than its source until CU-C10.
Reverse: none needed.
