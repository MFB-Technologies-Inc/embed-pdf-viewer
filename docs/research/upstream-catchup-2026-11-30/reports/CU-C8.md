# CU-C8: browser, Kotlin and .NET

`research/catchup-2026-11-30-platforms`, cut from `research/catchup-2026-11-30-c6b` at `3cad9f3a5`,
puts D-1's assignment and the catch-up's form and annotation surface into uniffi, Kotlin and .NET,
and adds a browser test that reaches it through `WasmKernel`. Every new call and member has a test
on each platform, and no row is worse than `4fd07c5f4`. `epdf-capi` needs nothing (CU-C8-D7).
win-x64 was not run: there is no Windows host. Decisions are in
[`../decisions/CU-C8.md`](../decisions/CU-C8.md).

CU-C7 landed during the job: `research/catchup-2026-11-30-plugins` at `3bc3b31e4` is merged in as
`c7c9f500b`, and every "Now" number below is from the merged tree. The merge's one conflict,
`crates/epdf-web/tests/form_groups.rs`, takes CU-C7's version, which makes the change this job had
made (CU-C8-D9).

## Commits

| Commit | Summary |
|---|---|
| `13feef5ae` | uniffi: `FormFieldAssignment` in place of `for_anyone` (D-1), the placeholder, lock and image-field members, the ten form handle calls, the fill item, hit, settings and settings-control members, `RecordAccent.setting`, a lent record's placeholder and outline; Rust tests in `form` and `epdf-viewer-host` |
| `ae8940015` | `crates/epdf-web/tests/form_assignment.rs`; `form_groups.rs` and `picture_buttons.rs` follow the catch-up's rows |
| `3082a1fe3` | .NET: the surface on `FormCapability`, `AnnotationInfo` and the form types, `ForAnyone` removed, `FormAssignmentTests`, `PublicAPI.Unshipped.txt` (305 lines added, 26 removed), `csharp-api-coverage.json` |
| `81c23d5cb` | Kotlin: the surface on `FormCapability` and `AnnotationInfo`, `FormAssignmentTest`, a device test, `embedpdf.api` (12 lines added), the Kotlin and Swift coverage rows |
| `c7c9f500b` | Merge of CU-C7 (`3bc3b31e4`) |
| `d5a4e55b0` | The coverage row that excludes CU-C7's `page_items_with_scenes` in the three manifests (CU-C8-D8) |
| the docs commit | this report, `decisions/CU-C8.md`, the ledger, `scripts/cu-c8/` |

## What each platform exposes

The work order is `reports/CU-C3.md` ("CU-C8 and CU-C9: what each wrapper exposes") and the
"for CU-C8" lists of `reports/CU-C6a.md` and `reports/CU-C6b.md` (CU-C6b-D9).

| Surface | uniffi | Kotlin | .NET | Browser |
|---|---|---|---|---|
| Assignment (D-1) | `FormFieldAssignment` (`Group { group_id }`, `Anyone`, `Unassigned`) on `FormField`, `FormCreateFieldInput`, `FormFieldPatch`, `FormFillItem`, `DesignGroupChanged`; `for_anyone` removed (CU-C8-D4) | generated, `FormFieldAssignment*` aliases | `FormFieldAssignment` records; `ForAnyone` removed from `PublicAPI.Unshipped.txt` | rows as upstream |
| Placeholder, lock, image field | `FormField.placeholder`, `.locked_by` (`FormFieldSignatureLock`, `FormFieldLockSource`); `Pushbutton.takes_image`; create and patch `placeholder`, `takes_image`; patch key `Placeholder` | generated | `Placeholder`, `LockedBy`, `Pushbutton.TakesImage`, the input and patch members, `FormFieldPatchKey.Placeholder` | as upstream |
| Form handle calls | `assign`, `can_assign`, `design_assignment`, `set_design_assignment`, `is_designing`, `layer_mode`, `purposes`, `validate_values`, `prefill`, `set_field_image` (CU-C8-D3) | the same names on `FormCapability` | `AssignAsync`, `CanAssignAsync`, `GetDesignAssignmentAsync`, `SetDesignAssignmentAsync`, `IsDesigningAsync`, `GetLayerModeAsync`, `GetPurposesAsync`, `ValidateValuesAsync`, `PrefillAsync`, `SetFieldImageAsync` | by name through the form harness |
| Results | `FormValidationResult.required`; `FormValuesValidation`, `FormInvalidValue`; `FormPrefillResult`, `FormPrefillSkip`, `FormPrefillSkipReason`; `FormPurpose`; `FormLayerMode` | generated | records and enums of the same names | as upstream |
| Fill item and hit | `assignment`, `yours`, `purpose`, `format`, `placeholder`, `placeholder_align` (`FormPlaceholderAlign`), `hint`; `FormFillControl::Image { has_image }`; `FormWidgetHit.image_box` | generated, `FormFillControlImage` | the same, `FormFillControl.Image` | as upstream |
| Settings | `fields.tint_color`, `anyone_tint_color`, `placeholder`, `required`; `tools_json`; patch members and clears; controls `Assignment` and `Format` with `assignments`, `format_kinds`, `date_patterns`, `time_patterns`, `trimmed`, `max_length` (CU-C8-D5) | generated | the same | as upstream |
| Lent records | `RecordAccent.setting`; `AnnotationRecord.placeholder` (`RecordPlaceholder`) and `.outline` (`RecordOutline`), defaulted (CU-C8-D6) | `AnnotationInfo.placeholder`, `.outline` | `RecordAccent.Setting`, `AnnotationInfo.Placeholder`, `.Outline` | as upstream |

`design_group` and `set_design_group` stay, as upstream keeps `getDesignGroup` and
`setDesignGroup`. The FFI's `set_button_image` stays the engine's verb for any push button;
`set_field_image` is the plugin's, which fills an image field in (CU-C8-D3).

## Tests added or changed

| Where | Tests | What they prove |
|---|---|---|
| `crates/plugins/form/tests/ffi.rs` | 7 new, 6 changed for D-1 | a field's assignment, placeholder, lock and `takes_image`; a create and a patch send them, a placeholder clear, a set-and-clear refused; `assign`, `can_assign`, the design assignment and its event; `is_designing`, `layer_mode`, `purposes`; `validate`'s and `validate_values`' `required`, `prefill`; the fill item's new members and `Image` control, `image_box`, `set_field_image` and its refusal; the new settings, `tools_json`, the `Assignment` and `Format` controls |
| `crates/epdf-viewer-host/tests/{editing_workflows,viewer_host}.rs` | 1 extended, the others' inputs changed for D-1 | through the native engine: assignment and placeholder written, read and saved, an image field filled with `set_field_image` and read back after a save, a push button that takes no image refused |
| `crates/epdf-web/tests/form_assignment.rs` | 4 new | the same members and calls by name through `WasmKernel`, events through `$fn` |
| `crates/epdf-web/tests/{form_groups,picture_buttons}.rs` | 3 changed (CU-C8-D9) | the catch-up's rows: `assignment` on the stub field and the design event, `fieldRights` for anyone |
| `platforms/dotnet/EmbedPDF.Viewer.Tests/FormAssignmentTests.cs` | 6 new | the Rust tests' cases in C# on the native engine, with a lent widget's placeholder and outline in design mode |
| `platforms/dotnet/EmbedPDF.Viewer.Tests/{PictureButtonsTests,AnnotationInfoTests,NullArgumentTests}.cs` | changed | D-1; the record round trip with a tint setting, a placeholder and an outline; a valid `FormFieldAssignment` for the null-argument sweep |
| `platforms/android/.../test/.../FormAssignmentTest.kt` | 6 new | the same in Kotlin on the JVM |
| `platforms/android/.../test/.../{PictureButtonsTest,AnnotationInfoTest}.kt` | changed | D-1; the record round trip |
| `platforms/android/.../androidTest/.../DeviceViewerTest.kt` | 1 new, 1 changed | assignment, placeholder, an image field, assigning, the design assignment, the layer mode, the purposes, the value checks and prefill on the device |

## Results, base against now

Base is `4fd07c5f4`, run in `/workspaces/wt/base` for this job. Now is `c7c9f500b`, and `d5a4e55b0`
(its coverage row) where a row says so.

| Check | Where | Base `4fd07c5f4` | Now |
|---|---|---|---|
| touched crates with their `uniffi` features (`epdf-ffi`, `-plugin-form`, `-plugin-annotation`, `epdf-viewer-host`) | container arm64 | 476 passed, 0 failed | 488 passed, 0 failed |
| `cargo test --workspace --no-fail-fast` | container arm64 | 3,759 passed, 0 failed, 2 ignored (CU-C6b at `889d1d9b6`) | 3,767 passed, 0 failed, 2 ignored |
| `cargo +1.100.0 fmt --check`, `clippy --all-targets` on the touched crates | container arm64 | | exit 0, 0; no warning |
| `epdf-web` wasm tests | container arm64 | 67 passed, 11 binaries | 71 passed, 12 binaries |
| `dotnet test` `EmbedPDF.Tests`, net10.0 and net11.0 | container arm64 | 36 of 36 each | 36 of 36 each |
| `dotnet test` `EmbedPDF.Viewer.Tests` | container arm64 | 1,165 passed, 4 skipped of 1,169 each | 1,171 passed, 4 skipped of 1,175 each |
| `dotnet test` `EmbedPDF.Models.Tests` | container arm64 | 163 passed, 1 skipped each | 163 passed, 1 skipped each |
| parity self-test | container arm64 | 16 of 16 | 16 of 16 |
| packaging unit tests | container arm64 | OK | OK |
| C# API coverage | container arm64 | 889 members (748 ported, 141 exclusions) | 903 (758 ported, 145 exclusions); the final row's first run, before the `page_items_with_scenes` row, exited 1 on that member |
| `pack.sh`, `validate.sh` linux-arm64 | container arm64 | PASS | PASS |
| `dotnet test`, parity, packaging, C# coverage, `pack.sh`, `validate.sh` linux-x64 | container amd64, Rosetta | `JintScriptEngineTests` on net10.0: 20 of 21 (`ADeepRecursionIsABudgetFailure`) | `EmbedPDF.Tests` 36 of 36 each; `Viewer.Tests` 1,171 passed and 4 skipped of 1,175 on net11.0, 1,170 and 1 failed on net10.0 (`ADeepRecursionIsABudgetFailure`, as at base); `Models.Tests` 163 and 1 skipped each; parity 16 of 16 (rerun, see below); packaging OK (4 skipped); C# coverage 903; pack and validate PASS |
| `pack.sh`, `validate.sh` osx-arm64 | Mac | | PASS |
| `pack.sh`, `validate.sh` osx-x64 | Mac, Rosetta | | PASS |
| `check-dotnet-engine.sh` | container arm64; Mac | container exit 0, `current 0.0.0-engine.1524e55c9d8cb1bf` | container exit 69 (`gh` has no token); Mac exit 1 at `d5a4e55b0`: pinned `0.0.0-engine.1524e55c9d8cb1bf`, the tree hashes to `0.0.0-engine.b22fb3ccbd1eac5f`, unpublished (CU-C8-D11) |
| Kotlin API coverage | container amd64; Mac | 882 members (746 ported, 136 exclusions) | 896 (756 ported, 140 exclusions), on the Mac after the last row; the container's final run counted 895 before it |
| Swift API coverage, `--allow-pending` | Mac | fails on 7 members | fails on the same 7; 10 rows pending CU-C9 |
| Android Python unit tests | container amd64 | OK | OK |
| `test-command-context.sh` | container amd64 | 1 of 1; the checksum gate rejects the corrupted copy | the same |
| Gradle JVM tests, six modules | container amd64 | 965 tests, 0 failures, 1 skipped | 971 tests, 0 failures, 1 skipped (`FormAssignmentTest`'s 6) |
| `apiCheck` | container amd64 | exit 0 | exit 0 after `apiDump` |
| `build-aar.sh`, 16 KB checks | container amd64 | exit 0; `LOAD` alignment `0x4000` for both `.so` in both ABIs; test APK 16 KB aligned; `bindings-release.aar` 44,284,633 bytes | the same; `bindings-release.aar` 44,865,606 bytes, sha256 `9d443dc62eaac3154828c54f3b43e6023ad7d449f905519107da839371a3412f` |
| `connectedDebugAndroidTest`, `Pixel_4` `ps16k` (`CP31.260623.012`, page size 16384), three modules | Mac | 18 tests, 1 failure (`embedpdf` 9, `javascript` 5, `compose` 4) | 19 tests, the same 1 failure (`embedpdf` 10 with the new device test) |
| win-x64 | | not run | not run |

On linux-x64, `JintScriptEngineTests.ADeepRecursionIsABudgetFailure` fails on net10.0 alone
(`The script sandbox has been disposed`, where the test wants a budget error), and fails the same
way at `4fd07c5f4` (`dotnet-base-linux-x64-jint/`), so it is the amd64-under-Rosetta host, not this
job. The x64 parity row first exited 1: the arm64 run had left an arm64 app host in
`EmbedPDF.Parity/bin`, which the shared worktree handed to x64; with `bin` and `obj` removed it
passed 16 of 16 (`parity-rerun.log`).

The one emulator failure at both ends is `DeviceKeyStoreTest.aKeyThatNeedsTheUserIsPermissionDeniedUserNotAuthenticated`:
`Secure lock screen must be enabled to create keys requiring user authentication`. The AVD has no
lock screen; nothing this job touched is involved.

A head run before the merge (`3cad9f3a5` plus this job's changes) gave the same picture: 487 touched
crate tests, 3,766 workspace, 71 `epdf-web`, `EmbedPDF.Viewer.Tests` 1,170 passed and 1 failed (the
null-argument sweep had no `FormFieldAssignment` value, fixed in `3082a1fe3`), 969 JVM tests with
`SignatureRoutesTest`'s 3 skipped (no built `packages/core/signature/dist` in the worktree; the
final run used one copied from CU-C7's worktree, built from the same source), and 19 emulator
tests with the same one failure.

## Where each step ran

The arm64 container `embed-pdf-catchup1130` ran Rust, the browser and the .NET rows for
linux-arm64, in `/workspaces/wt/CU-C8` and the base worktree `/workspaces/wt/base` (target
`/workspaces/target-c8-base`). Kotlin and linux-x64 ran in `cu-c8-x64-1130`, an amd64 container on
the same volume (CU-C8-D1), with targets `/workspaces/target-c8-x64` and
`/workspaces/target-base-x64` and .NET SDK 11.0.100 with runtime 10.0.15 installed in
`/workspaces/tools/dotnet-x64`. The Android slices were built in a temporary amd64 container
(CU-C8-D2). The Mac ran `pack.sh` and `validate.sh` for osx-arm64 and osx-x64 (cargo built
`epdf-capi` for the two Apple targets into a scratch target dir, with .NET SDK 11.0.100 and runtime
10.0.15 for each architecture in the job's scratch dir, osx-x64 under Rosetta),
`check-dotnet-engine.sh` (the container's `gh` has no token), and the emulator runs from
`.claude/worktrees/c8-edit` and `.claude/worktrees/c8-base-mac` with each tree's container-built
AAR libraries and generated bindings copied in (`scripts/cu-c8/emulator.sh`). No Node tool ran on
the Mac. `dotnet.sh` points `<checkout>/target` at its cargo target dir, as
the 2026-11-27 script did; the base run repointed `/workspaces/wt/base/target` to
`/workspaces/target-c8-base`, which CU-C7 met (CU-C7-D10). `libs-setup.sh` added linux-x64 and
the 2026-11-27 Android slices to the base worktree's `build/libpdfium`.

## What CU-C9 (Swift) must add

The uniffi surface above is shared, so the Swift package does not compile against it until CU-C9
adds the following in `platforms/apple/EmbedPDF`:

1. `Tests/EmbedPDFTests/PictureButtonsTests.swift`: the 13 `forAnyone` lines become `assignment`
   (`.anyone`, `.unassigned`; an assignment beside `groupId` is refused), and the 6
   `.pushbutton(hasImage:)` values take `takesImage: false`.
2. `Tests/EmbedPDFTests/FormGroupsTests.swift:103`: `.designGroupChanged` now carries
   `(groupId, assignment)`; the one-binding pattern must name both.
3. `Sources/EmbedPDF/Plugins/Form.swift`: typealiases for `FormFieldAssignment`,
   `FormFieldSignatureLock`, `FormFieldLockSource`, `FormValuesValidation`, `FormInvalidValue`,
   `FormPrefillResult`, `FormPrefillSkip`, `FormPrefillSkipReason`, `FormPurpose`, `FormLayerMode`,
   `FormPlaceholderAlign`, `RecordPlaceholder`, `RecordOutline`; `FormCapability` methods for the
   ten handle calls (`assign`, `canAssign`, `designAssignment`, `setDesignAssignment`,
   `isDesigning`, `layerMode`, `purposes`, `validateValues`, `prefill`, `setFieldImage`), with
   `PDFError` throws as the file's other calls.
4. `Sources/EmbedPDF/Plugins/AnnotationInfo.swift`: `placeholder` and `outline` read from the
   record, and passed back in `record` (line 79), so the round trip keeps them.
5. `platforms/apple/swift-api-coverage.json`: map the ten form rows marked `"pending": "CU-C9"` to
   their Swift symbols, then run `check-swift-api-coverage.py`; the 7 members the Swift check
   already names at `4fd07c5f4` stay as they are (CU-C8-D8).
6. Tests on the native engine mirroring `FormAssignmentTests.cs` (six cases), plus
   `AnnotationInfoTests.swift`'s round trip with a tint setting, a placeholder and an outline.

Records built in Swift keep compiling: `RecordAccent(color:strength:)` and `AnnotationRecord(...)`
default the new members (CU-C8-D6).

## Not done

- win-x64: no Windows host.
- `EmbedPDF.Runtime` for the new engine hash is unpublished; re-pinning is CU-C10's (CU-C8-D11).
- The `DeviceKeyStoreTest` case that needs a secure lock screen fails on the AVD at both base and
  head; the AVD has no lock screen.
- Swift: CU-C9.

## Evidence

Container logs are in `/workspaces/logs/CU-C8/` (`base/`, `head*/`, `final/`, `api*/`,
`dotnet-{base,head,final}-linux-arm64/`, `dotnet-final-linux-x64/`, `dotnet-base-linux-x64-jint/`,
`kotlin-{base,head,final}/`), the Mac's in the job's scratch dir under `c8/logs/`
(`dotnet-{head,final}-osx-{arm64,x64}/`, `emulator-{base,head,final}/`),
and the slice build logs in `~/repos/embed-pdf-runtime-builds/c1130-571ae44f4/android-logs/`.
Scripts are in [`../scripts/cu-c8/`](../scripts/cu-c8/).

## Left for CU-C11

`/workspaces/wt/CU-C8`, `/workspaces/target-c8`, `/workspaces/target-c8-base`,
`/workspaces/target-c8-x64`, `/workspaces/target-base-x64`, `/workspaces/tools`, the container
`cu-c8-x64-1130`, the host worktrees `.claude/worktrees/c8-edit` and `c8-base-mac`, the Mac's
scratch target dir and .NET installs, and the bundle. The slice archives stay in
`~/repos/embed-pdf-runtime-builds/c1130-571ae44f4/android/` for CU-C10.
