# CU-C7 decisions

## CU-C7-D1. A new worktree and branch, edits from a host worktree, an amd64 container for Kotlin

Decision: `research/catchup-2026-12-01-platforms` was made with `git worktree add -b` at `85b890d07`
(CU-C6c's tip) in `/workspaces/wt/CU-C7`, as the plan's branch table says. Source edits were made in
the detached host worktree `.claude/worktrees/c7-edit` and copied in with `scripts/cu-c7/sync.sh`;
`cargo fmt` output and the regenerated `PublicAPI.Unshipped.txt` and `embedpdf.api` came back with
`pull.sh`. Arm64 cargo builds use `/workspaces/target`, the container's one target dir. The Kotlin
rows ran in `cu-c7-x64-1201`, a `linux/amd64` container from `embedpdf-dev:20261127-94822b7a9e29` on
the `embedpdf-catchup1201` volume (the arm64 image has no Android SDK or NDK), with its own target
dir `/workspaces/target-x64`, `kotlinc` 2.2.21 and `jna-5.19.1.jar` in `/workspaces/tools`.
Reason: the 2026-11-30 CU-C8 layout (its CU-C8-D1).
Cost: none beyond the second container, which CU-C10 removes.

## CU-C7-D2. The Android slices are built locally at runtime `b1b66a3f9`

Decision: `libembedpdf-runtime-android-arm64-b1b66a3f9.tar.gz` (sha256 `4d510b06...`) and
`android-x64` (`e1259128...`) were built in a temporary `linux/amd64` `debian:trixie` container from
the host runtime repo's `catchup/2026-12-01-runtime` with the fork's `build-target.sh` and
`package-target.sh` (`scripts/cu-c7/slices-run.sh`), and kept in
`~/repos/embed-pdf-runtime-builds/c1201-b1b66a3f9/android/`. The first run failed in 4 s: the
2026-11-30 scripts ran setup and build in two `--rm` containers, so the build container had no `git`.
`slices-run.sh` now runs both in one. The base worktree fetched its own pins' slices
(`571ae44f4`) with its `fetch-android-runtime.sh` (`scripts/cu-c7/libs-base.sh`).
Reason: the fork's Android slices are on no release until CU-C9 publishes `runtime-<sha>`.
Cost: the AAR and the emulator run on slices nobody else has; CU-C9 re-pins.

## CU-C7-D3. The repeat option is `repeat_as`, not `as_`

Decision: `FormRepeatOptions { pages: FormRepeatPages, repeat_as: Option<FormRepeatAs> }`, where the
work order (`reports/CU-C3.md`) wrote `as_`. Kotlin reads it as `repeatAs`, .NET's public record as
`As`. The pages are `FormRepeatPages::{All, Pages { pages }}`; .NET calls the list case
`FormRepeatPages.Listed` (a nested `Pages` record holding a `Pages` member would not compile in C#)
and Kotlin aliases it `FormRepeatPagesList`.
Reason: `as` is a keyword in Kotlin and Swift, and uniffi's escaping of a trailing underscore
differs by binding; a plain name needs none.
Cost: the member name differs from upstream's `as` in the uniffi bindings only.

## CU-C7-D4. `FormRepeatResult` carries what the plugin resolves, not `as`

Decision: `FormRepeatResult { fields, widgets, widgets_json, dropped_json }`, decoded by the same code
as `FormDuplicateResult`. The engine's item has `as`, but the plugin's `repeat()` resolves only
`{ fields, widgets, dropped }` (`write/fields.rs`), as upstream's does.
Reason: the wrapper exposes the plugin's answer.
Cost: a caller that left `repeat_as` out learns the mode only from the result's shape.

## CU-C7-D5. `has_values_list` is positional in .NET

Decision: `FormFieldDetail.Checkbox(Checked, ExportValue, HasValuesList)` and
`Radio(Value, RadiosInUnison, NoToggleToOff, HasValuesList)`, the way 2026-11-30 added `TakesImage`
to `Pushbutton`.
Reason: the records mirror the uniffi enum case by case.
Cost: the constructors and `Deconstruct` change shape; the package is pre-release.

## CU-C7-D6. Coverage rows for the CU-C6a members

Decision: `scripts/cu-c7/coverage-rows.py` adds seven rows to each manifest. The form plugin's
`repeat` and `can_repeat` map to `RepeatAsync`/`CanRepeatAsync` and `repeat`/`canRepeat`, and are
`pending` `CU-C8` in Swift. The signature plugin's `finish` and `can_finish` (D-2: browser and Swift
only) are `pending` `CU-C8` in Swift, `pending` `phase-2-finish` in Kotlin, and excluded `no-export`
in C#. The Kotlin check takes only a `phase-<n>` pending and requires an exclusion to match Swift's,
so `phase-2-finish` names D-2. The form plugin's host lens for the signing day (`commit_draft_texts`,
`set_signing_date`, `validate_confirmed`) is excluded `host-integration` in all three.
Reason: every Rust member is accounted for, and the Swift rows say what CU-C8 owes.
Cost: two Kotlin rows stay pending for good unless the user overturns D-2 for Android.

## CU-C7-D7. No wrapper reads the open answer's protection (CU-C5-D7)

Decision: no wrapper change and no new test. The .NET facade's `PdfEngine.OpenAsync`
(`platforms/dotnet/EmbedPDF/PdfEngine.cs`) reads only the document handle, and `epdf-capi`'s
`opened()` (`crates/epdf-capi/src/operations.rs`) reads only `error`. Kotlin and .NET open documents
through `epdf-viewer-host`, and their `protection()` reads the `signatures.list` snapshot, as CU-C5
found. The existing facade and viewer tests open unsigned files and pass.
Reason: nothing assumed `null`.
Cost: none.

## CU-C7-D8. The browser's finish test stops before the key

Decision: `crates/epdf-web/tests/form_repeat.rs` reaches `finish` and `canFinish` by name: with no
signature support `canFinish` is `false` and `finish` rejects `not-found`; with an unsigned field
listed `canFinish` is `true` and `finish` rejects `invalid-input` for the missing key before it
writes anything. A signed or incomplete finish through `WasmKernel` would need a JavaScript key and a
stub engine that seals.
Reason: the transport is what this crate owns; the signing flow is covered by CU-C6a's Rust tests and
the signing-flow vectors.
Cost: the browser has no end-to-end finish test.

## CU-C7-D9. A native-engine radio reads `has_values_list` false

Decision: the native-engine tests (Rust, Kotlin, .NET) read `has_values_list` on a radio group the
test creates, which has no `/Opt`, and assert `false`; the `true` case is decoded in
`crates/plugins/form/src/ffi.rs`'s unit test and through the browser's stub engine.
Reason: no fixture has a toggle field with a values list.
Cost: no platform reads `true` from a real file.

## CU-C7-D10. .NET's `SignatureMode` gains `Finish`

Decision: `EmbedPDF.SignatureMode` gets `Finish` between `Visual` and `Ask` (`Ask` moves from 2 to
3), in `platforms/dotnet/EmbedPDF.Viewer/Plugins/Signature.Types.cs` and `PublicAPI.Unshipped.txt`.
`EnumMirrorTests.CasesMatchInOrder` failed on both target frameworks at `85b890d07`, once CU-C6a put
`Finish` in the uniffi record; the mirror converts by ordinal, so `Ask` read as `Finish`.
Reason: the mirror must match the generated enum case for case; D-2 keeps `finish()` itself out of
.NET, but the mode is a setting value .NET already reads.
Cost: `Ask`'s numeric value changes in a pre-release package.
