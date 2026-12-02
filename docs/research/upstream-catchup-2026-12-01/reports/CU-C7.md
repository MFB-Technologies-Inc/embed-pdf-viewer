# CU-C7: browser, Kotlin and .NET

`research/catchup-2026-12-01-platforms`, cut from `research/catchup-2026-12-01-plugins` at
`85b890d07`, puts D-1's `forms.repeat` into the uniffi form handle, Kotlin and .NET, and adds a
browser test that reaches `repeat`, `canRepeat`, `hasValuesList`, `finish` and `canFinish` through
`WasmKernel` (D-2's browser half). Every new call has a test on each platform, and no row is worse
than `8981b9b5d`. One row was worse at the branch point and is fixed here: .NET's
`EnumMirrorTests` failed on `SignatureMode.Finish`, which CU-C6a added to the uniffi record
(CU-C7-D10). win-x64 was not run: there is no Windows host. Decisions are in
[`../decisions/CU-C7.md`](../decisions/CU-C7.md); no new Rust-only divergence.

## Commits

| Commit | Summary |
|---|---|
| `f7ebf994b` | uniffi: `FormHandle.repeat` and `can_repeat`, `FormRepeatOptions`, `FormRepeatPages`, `FormRepeatAs`, `FormRepeatResult`, `has_values_list` on `FormFieldDetail::Checkbox` and `::Radio`; unit tests in `crates/plugins/form/src/ffi.rs` and a native-engine test in `crates/epdf-viewer-host/tests/editing_workflows.rs` |
| `f6459dfce` | `crates/epdf-web/tests/form_repeat.rs`: the five members by name through `WasmKernel` |
| `134c7ddc7` | .NET: `RepeatAsync`, `CanRepeatAsync`, the repeat types, `HasValuesList`, `SignatureMode.Finish`, `FormRepeatTests`, `PublicAPI.Unshipped.txt` (80 lines added, 5 removed), `csharp-api-coverage.json` |
| `a44b19f6e` | Kotlin: `repeat` and `canRepeat` on `FormCapability`, the type aliases, `FormRepeatTest`, `embedpdf.api` (2 lines); the Kotlin and Swift coverage rows |
| the docs commit | this report, `decisions/CU-C7.md`, the ledger, `scripts/cu-c7/` |

## What each platform exposes

The work order is `reports/CU-C3.md` ("CU-C7 and CU-C8: what each wrapper exposes"), with
`reports/CU-C6a.md`'s "For CU-C7" list.

| Surface | uniffi | Kotlin | .NET | Browser |
|---|---|---|---|---|
| Repeat (D-1) | `FormHandle::repeat(field_ref, FormRepeatOptions, cancel) -> FormRepeatResult` | `FormCapability.repeat(field, options)` | `FormCapability.RepeatAsync(field, options?, ct)` | `form.repeat(ref, { pages, as })` |
| Can repeat | `FormHandle::can_repeat(field_ref) -> bool` | `canRepeat(field)` | `CanRepeatAsync(field, ct)` | `form.canRepeat(ref)` |
| Options | `FormRepeatOptions { pages, repeat_as }`, `FormRepeatPages::{All, Pages { pages }}`, `FormRepeatAs::{Boxes, Fields}` (CU-C7-D3) | aliases `FormRepeatOptions`, `FormRepeatPagesAll`, `FormRepeatPagesList`, `FormRepeatAs` | `FormRepeatOptions { Pages, As }`, `FormRepeatPages.All`, `.Listed`, `FormRepeatAs` | as upstream |
| Result | `FormRepeatResult { fields, widgets: Vec<AnnotationRef>, widgets_json, dropped_json }` (CU-C7-D4) | alias | `FormRepeatResult` record | `{ fields, widgets, dropped }` |
| Values list | `has_values_list` on `Checkbox`, `Radio` | generated | `HasValuesList` on `Checkbox`, `Radio` (CU-C7-D5) | `hasValuesList` on the rows |
| Finish (D-2) | `SignatureMode::Finish` (CU-C6a); `finish` is CU-C8's | `SignatureMode.FINISH` through the alias; no `finish` (D-2) | `SignatureMode.Finish` (CU-C7-D10); no `finish` (D-2) | `signature.finish(options)`, `canFinish()` |

The open answer's protection (CU-C5-D7) needed no wrapper change: nothing outside `epdf-viewer-host`
reads it (CU-C7-D7).

## Tests added

| Where | Tests | What they prove |
|---|---|---|
| `crates/plugins/form/src/ffi.rs` | 2 unit | a radio and a checkbox row decode `hasValuesList`, an older row reads `false`; the options go to the plugin as `{ pages, as? }` |
| `crates/epdf-viewer-host/tests/editing_workflows.rs` | 1 | through the native engine on `report.pdf`: `can_repeat` true for a text field and false for a signature field, whose repeat is `invalid-input`; a text field repeated as boxes onto all 6 pages (5 new widgets) and undone back to 1; an image field repeated as fields onto pages 2 and 3, each copy on its page and still an image field; a created radio's `has_values_list` false |
| `crates/epdf-web/tests/form_repeat.rs` | 4 | over a stub engine: `hasValuesList` on a radio row, `canRepeat` true, false for a signature field and a missing one; `repeat` sends one `forms.repeat` op (`'all'` with `as`, a page list as refs) and resolves the engine's fields and widgets; a bad `as` is `invalid-input`; `canFinish` false and `finish` `not-found` with no signature support, `canFinish` true and `finish` `invalid-input` for the missing key with an unsigned field listed (CU-C7-D8) |
| `platforms/android/.../test/.../FormRepeatTest.kt` | 3 | the native-engine cases in Kotlin on the JVM |
| `platforms/dotnet/EmbedPDF.Viewer.Tests/FormRepeatTests.cs` | 3 | the same in C# |

## Results, base against head

Base is `8981b9b5d` in `/workspaces/wt/base`, head is `a44b19f6e` (the code commits above; the
docs commit changes no source). Logs are named in "Evidence".

| Check | Where | Base `8981b9b5d` | Head |
|---|---|---|---|
| touched crates (`epdf-plugin-form` with `uniffi`, `epdf-viewer-host`, `epdf-ffi`) | container arm64 | | 420 passed, 0 failed |
| `cargo test --workspace --no-fail-fast` | container arm64 | 3,798 passed, 0 failed, 2 ignored (CU-C6c at `85b890d07`) | 3,801 passed, 0 failed, 2 ignored |
| `cargo +1.100.0 fmt --check`, `clippy --all-targets -D warnings` on the touched crates | container arm64 | | exit 0, 0 |
| `epdf-web` wasm tests | container arm64 | 71 passed (CU-C6b) | 75 passed |
| `dotnet test` `EmbedPDF.Tests`, net10.0 and net11.0 | container arm64 | 36 of 36 each | 36 of 36 each |
| `dotnet test` `EmbedPDF.Viewer.Tests` | container arm64 | 1,171 passed, 4 skipped of 1,175 each | 1,174 passed, 4 skipped of 1,178 each (the run before CU-C7-D10: 1,173 and 1 failed each) |
| `dotnet test` `EmbedPDF.Models.Tests` | container arm64 | 163 passed, 1 skipped each | 163 passed, 1 skipped each |
| parity self-test, packaging unit tests | container arm64 | 16 of 16, OK | 16 of 16, OK |
| C# API coverage | container arm64 | 903 members (758 ported, 145 exclusions) | 910 (760 ported, 150 exclusions) |
| `pack.sh`, `validate.sh` linux-arm64 | container arm64 | PASS | PASS |
| linux-x64 rows | container amd64, Rosetta | | `EmbedPDF.Tests` 36 of 36 each; `Viewer.Tests` 1,174 passed and 4 skipped of 1,178 each; `Models.Tests` 163 and 1 skipped each; parity 16 of 16; packaging OK (4 skipped); C# coverage 910; pack and validate PASS |
| `pack.sh`, `validate.sh` osx-arm64, osx-x64 | Mac (osx-x64 under Rosetta) | | PASS, PASS |
| Kotlin API coverage | container amd64 | 896 members (756 ported, 140 exclusions) | 903 (758 ported, 2 pending, 143 exclusions) |
| Swift API coverage, `--allow-pending` | container | fails on 7 members | fails on the same 7; 4 rows pending CU-C8 |
| Android Python unit tests | container amd64 | OK | OK |
| `test-command-context.sh` | container amd64 | 1 of 1 | 1 of 1 |
| Gradle JVM tests, six modules | container amd64 | 1,051 tests, 0 failures, 1 skipped | 1,054 tests, 0 failures, 1 skipped (`PointerLatencyTest`, as at base); `kotlin-final2/`, after the worktree got `node_modules` and the package `dist` builds of `/workspaces/wt/CU-C2` (same source), without which `SignatureRoutesTest` skipped (`kotlin-head/`, 1,052 and 2 skipped) |
| `apiCheck` | container amd64 | exit 0 | exit 0 after `apiDump` |
| `build-aar.sh`, 16 KB checks | container amd64 | exit 0; the same alignments; `bindings-release.aar` 44,870,728 bytes | exit 0; `LOAD` alignment `0x4000` for both `.so` in both ABIs; test APK 16 KB aligned; `bindings-release.aar` 45,220,748 bytes, sha256 `c2754edfe8cebce317a155811d993c7cbc01c0ebada09deeaeb2a4b4af32bda5` |
| `connectedDebugAndroidTest`, `Pixel_4` (`CP31.260623.012`, page size 16384), three modules | Mac | 20 tests, 1 failure (`embedpdf` 10, `javascript` 5, `compose` 5) | 20 tests, 1 failure (`embedpdf` 10, `javascript` 5, `compose` 5) |
| win-x64 | | not run | not run |

The one emulator failure is `DeviceKeyStoreTest.aKeyThatNeedsTheUserIsPermissionDeniedUserNotAuthenticated`
(`Secure lock screen must be enabled to create keys requiring user authentication`), as in every run
since 2026-11-27: the AVD has no lock screen.

## Engine hashes

The runtime move and the plugin port change both engine hashes. Nothing was re-pinned; CU-C9 does.

| Engine | Pinned at head | Base `8981b9b5d` tree | Head `a44b19f6e` tree |
|---|---|---|---|
| Android (`android-engine-hash.sh`) | `android-engine-bc81e3a13255af6f` | `bc81e3a13255af6f` | `07176a7be0de1b8a` |
| .NET (`dotnet-engine-hash.sh`) | `0.0.0-engine.88c9b87af4d6d494` | `88c9b87af4d6d494` | `0f45a14dd36a3e54` |

`check-dotnet-engine.sh` on the Mac exits 1 at head (`0.0.0-engine.0f45a14dd36a3e54` is
unpublished); `check-android-engine.sh` names `android-engine-07176a7be0de1b8a`. In the container
neither can reach GitHub (`gh` has no token, exit 69).

## Where each step ran

The arm64 container `embed-pdf-catchup1201` ran Rust, the browser and the .NET linux-arm64 rows in
`/workspaces/wt/CU-C7` and `/workspaces/wt/base`, target `/workspaces/target`. The amd64 container
`cu-c7-x64-1201` (CU-C7-D1) ran the Kotlin rows and linux-x64, target `/workspaces/target-x64`,
with `kotlinc` 2.2.21, `jna-5.19.1.jar` and .NET SDK 11.0.100 with runtime 10.0.15 in
`/workspaces/tools`. The Android slices came from a temporary `debian:trixie` amd64 container
(CU-C7-D2). The Mac ran `pack.sh` and `validate.sh` for osx-arm64 and osx-x64 (host cargo for the
two Apple targets into the job's scratch target dir, .NET SDK 11.0.100 and runtime 10.0.15 for
each architecture in the scratch dir), the engine checks, and the emulator runs from
`.claude/worktrees/c7-edit` and `.claude/worktrees/c7-base-mac` with each tree's container-built
jniLibs and generated bindings copied in. No Node tool ran on the Mac.

## What CU-C8 (Swift) must add

1. `Sources/EmbedPDF/Plugins/Form.swift`: typealiases for `FormRepeatOptions`, `FormRepeatPages`,
   `FormRepeatAs`, `FormRepeatResult`; `FormCapability.repeat(_:options:)` and `canRepeat(_:)`.
2. `Tests/EmbedPDFTests/FormTests.swift:88` binds `.checkbox(checked, _)`; the case now has three
   values (`has_values_list`), and `.radio` four.
3. `finish` and `can_finish` on the uniffi `SignatureHandle` (the work order's
   `SignatureFinishOptions` and `SignatureFinishResult`), `mark` optional on the sign and prepare
   inputs, then `Signature.swift`.
4. `platforms/apple/swift-api-coverage.json`: the four rows marked `"pending": "CU-C8"` (`repeat`,
   `can_repeat`, `finish`, `can_finish`) mapped to their Swift symbols; the 7 members the check names
   at `8981b9b5d` stay as they are.
5. The native form layer (#62) against a field repeated as boxes: a box on every page it lands on.

## Not done

- win-x64: no Windows host.
- `EmbedPDF.Runtime` `0.0.0-engine.0f45a14dd36a3e54` and `android-engine-07176a7be0de1b8a` are
  unpublished; re-pinning is CU-C9's.
- The `DeviceKeyStoreTest` case that needs a secure lock screen fails on the AVD at both ends.
- No device (instrumented) test calls `repeat`; the JVM tests do, on the same native engine.

## Evidence

Container logs are in `/workspaces/logs/CU-C7/` (`rust-head/`, `dotnet-{base,head,head2}-linux-arm64/`,
`dotnet-head-linux-x64/`, `api1/`, `kotlin-{head,base,final,final2}/`, `pnpm-install.log`), the Mac's in the job's scratch dir under
`c7/logs/` (`dotnet-head-osx-{arm64,x64}/`, `emulator-{head,base}/`), the slice build logs in
`~/repos/embed-pdf-runtime-builds/c1201-b1b66a3f9/android-logs/`. Scripts are in
[`../scripts/cu-c7/`](../scripts/cu-c7/).

## Left for CU-C10

`/workspaces/wt/CU-C7`, `/workspaces/target-x64`, `/workspaces/tools`, the container
`cu-c7-x64-1201`, the volume `cu-c7-android`, the host worktrees `.claude/worktrees/c7-edit` and
`c7-base-mac`, the Mac's scratch target dir and .NET installs, and the bundle. The slice archives stay
in `~/repos/embed-pdf-runtime-builds/c1201-b1b66a3f9/android/` for CU-C9.

## Fix round 1

The review's I1: .NET repeated a field onto every page when the caller named none, because
`RepeatAsync` took `options = null` and `FormRepeatOptions.Pages` started as `All`. Upstream's
`pages` is required (`packages/plugin/form/src/contract.ts:548`), the Rust plugin refuses missing
options or pages (`crates/plugins/form/src/write/fields.rs`), and uniffi and Kotlin have no
default. Now `FormRepeatOptions(FormRepeatPages Pages)` is a positional record with no parameterless
constructor, `RepeatAsync(FormFieldRef field, FormRepeatOptions options, CancellationToken)` has no
default for the options, and a null options or null `Pages` throws `ArgumentNullException` before
anything is sent (`platforms/dotnet/EmbedPDF.Viewer/Plugins/Form.cs`, `Form.Types.cs`, `Form.Ffi.cs`;
`PublicAPI.Unshipped.txt` 3 lines added, 2 removed by `scripts/cu-c7/dotnet-api.sh fix1-api`).
The review's M1 is also done: `FormRepeatAs` is in `EnumMirrorTests` and `EnumRangeTests`.

Covering tests, in `platforms/dotnet/EmbedPDF.Viewer.Tests/`: `FormRepeatTests.RepeatNeedsItsPagesNamed`
(the method's options parameter has no default; `FormRepeatOptions` has no parameterless constructor,
only one taking `FormRepeatPages`), `FormRepeatTests.RepeatWithoutPagesThrowsBeforeAnythingIsSent`
(null options and null pages throw `ArgumentNullException`; the field keeps its one widget), the
three earlier `FormRepeatTests` with explicit pages, `EnumMirrorTests.CasesMatchInOrder` for
`FormRepeatAs`, `EnumRangeTests` "repeat as", and the null-argument sweep with `FormRepeatOptions`
and `FormRepeatPages` values.

Command, in the arm64 container on `/workspaces/wt/CU-C7`: `dotnet test
platforms/dotnet/EmbedPDF.Viewer.Tests/EmbedPDF.Viewer.Tests.csproj` (log
`/workspaces/logs/CU-C7/fix1/viewer-test.log`): 1,178 passed, 4 skipped of 1,182 on net10.0 and on
net11.0, 0 failed (before the fix: 1,174 and 4 skipped of 1,178). The analyzer build
(`fix1-api/build2.log`) exits 0; `check-api-coverage.py --platform csharp` exits 0 with 910
members. The native surface is unchanged, so pack and validate were not rerun.
