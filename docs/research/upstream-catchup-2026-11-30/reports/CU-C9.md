# CU-C9: Swift on the Mac

`research/catchup-2026-11-30-swift`, cut from `research/catchup-2026-11-30-platforms` at
`8ae5552fd`, builds the four Apple fork slices for runtime `571ae44f4`, packages the engine
framework locally and gives the Swift package everything CU-C8's work list names. All three Swift
runs pass at head: 634 `EmbedPDFTests` on the iOS simulator, macOS arm64 and macOS x86_64, where
`4fd07c5f4` passes 628; the six new `FormAssignmentTests` are the difference. The coverage check
fails on the same 7 members as at `4fd07c5f4`, byte for byte, and the 10 rows CU-C8 left pending
are mapped. One gap CU-C8's list missed came up in the tests: `ToolID` had no constants for the
catch-up's eight new form tools (CU-C9-D3). Neither `Package.swift` was touched; until CU-C10
re-pins, the branch's Swift package builds only against the local engine (CU-C9-D4). Decisions are
in [`../decisions/CU-C9.md`](../decisions/CU-C9.md).

## Commits

| Commit | Summary |
|---|---|
| `44d1374b6` | `Form.swift`, `AnnotationInfo.swift`, `ToolID.swift`, `swift-api-coverage.json` |
| `a47b03f3f` | `FormAssignmentTests.swift`; `PictureButtonsTests`, `FormGroupsTests`, `AnnotationInfoTests` and `WireValueTests` follow the catch-up |
| the docs commit | this report, `decisions/CU-C9.md`, the ledger, `scripts/cu-c9/` |

## Slices and framework

`scripts/cu-c9/slices.sh` cloned the `9472117ed` fork tree and built the four targets at
`571ae44f46df1e02b06d0c2823e5370d4bd47521` (CU-C9-D1). No gclient resync was needed this time; each
target took about a minute.

| Target | Build | `libembedpdf.a` sha256 |
|---|---|---|
| `ios-arm64` | 59 s | `987c2957c23a0c6f0f57b5c34ca2520eb750f042a48f5fab3fbf3371ed8e808a` |
| `ios-sim-arm64` | 52 s | `62c87d341dcdb2e9a4f4f62b2149efd73581f36e73c2f492808565f0aaeb92f8` |
| `darwin-static-arm64` | 57 s | `3bd728de474e916f76f7a58f89efb1900e76755bda48963b123977eabba25bcb` |
| `darwin-static-x64` | 61 s | `c63a7bb339629cb17c5dad13c3d993bf06f809f18839fc8f4eddd44f734d0ce8` |

CU-C1 found no export change between `9472117ed` and `571ae44f4`
([`CU-C1.md`](CU-C1.md), "Export diff"). `scripts/cu-c9/slice-exports.sh` checks the same per
slice with Rust 1.100.0's `llvm-nm -gUj`: every new archive exports 604 `EPDF` and 433 `FPDF`
names, the same set as the `9472117ed` archive of its target, with no line of difference. The four
tarballs and their `SHA256SUMS` are in `~/repos/embed-pdf-runtime-builds/c1130-571ae44f4/apple/`.

`build-xcframework.sh` (`LIB_ROOT` at the new staging root, `EMBEDPDF_NM` the `llvm-nm` above,
`CARGO_BUILD_JOBS=8`) took 797 s and printed `native graph verified`.
`package-engine-framework.sh` wrote `EmbedPDFBindings.xcframework.zip`, 118,348,196 bytes, SwiftPM
checksum `15ff842aa628c0647f3821e58f243044d3191c7e840b3726790c10db2e6921d5` (`swift package
compute-checksum` agrees). `apple-engine-hash.sh` gives `ea2965b0e5754566` for the tree at
`a47b03f3f`, the engine CU-C10's train would publish. `APPLE_CRATES` matches the local crates
`epdf-viewer-host` links (`apple-crates.py`: none missing, none extra), so it is unchanged.

## Swift API added

Aliases: `FormFieldAssignment`, `FormFieldSignatureLock`, `FormFieldLockSource`,
`FormValuesValidation`, `FormInvalidValue`, `FormPrefillResult`, `FormPrefillSkip`,
`FormPrefillSkipReason`, `FormPurpose`, `FormLayerMode`, `FormPlaceholderAlign`,
`RecordPlaceholder`, `RecordOutline`.

```swift
FormCapability.assign(_ fields: [FormFieldRef], to: FormFieldAssignment) async throws(PDFError) -> [FormField]  // @discardableResult
FormCapability.canAssign(_ assignment: FormFieldAssignment) async throws(PDFError) -> Bool
FormCapability.designAssignment() async throws(PDFError) -> FormFieldAssignment
FormCapability.setDesignAssignment(_ assignment: FormFieldAssignment) async throws(PDFError)
FormCapability.isDesigning() async throws(PDFError) -> Bool
FormCapability.layerMode() async throws(PDFError) -> FormLayerMode
FormCapability.purposes() async throws(PDFError) -> [FormPurpose]
FormCapability.validateValues() async throws(PDFError) -> FormValuesValidation
FormCapability.prefill() async throws(PDFError) -> FormPrefillResult  // @discardableResult
FormCapability.setFieldImage(_ field: FormFieldRef, image: Data?) async throws(PDFError) -> FormField  // @discardableResult
AnnotationInfo.placeholder: RecordPlaceholder?
AnnotationInfo.outline: RecordOutline?
ToolID.formImage, .signerSignature, .signerInitials, .signerDateSigned, .signerName,
  .signerEmail, .signerOrganization, .signerOrganizationTitle
```

`AnnotationInfo.record` passes `placeholder` and `outline` back, so the round trip keeps them.
The field's `assignment`, `placeholder`, `lockedBy` and `takesImage`, the fill item's and hit's new
members, the `image` fill control, the new settings and settings controls, and
`.designGroupChanged(groupId:assignment:)` arrive through the generated records the aliases expose.
The source breaks are D-1's: `FormField.forAnyone` and the input's and patch's `forAnyone` are gone
(no shim), `.pushbutton` carries `takesImage`, and `.designGroupChanged` carries two values.

## Tests

`FormAssignmentTests`, 6 tests on `report.pdf`, the cases of .NET's `FormAssignmentTests`: an
assignment, a placeholder and an image field written, refused when blank, patched, saved and read
back, and a placeholder cleared; fields assigned, a signature field refused `.anyone`, and the
design assignment set and announced with `(nil, .anyone)`; design mode and the layer's mode, a lent
widget's placeholder and outline, and the seven purposes; `validateValues` and `prefill` on a
required email field; an image field as an `.image(hasImage:)` control and an image box, a picture
put in and taken out with `setFieldImage`, a text field refused; and the look settings, `toolsJson`,
and the panel's assignment, format and placeholder controls.
`PictureButtonsTests.anyonesAssignmentIsCreatedPatchedAndSaved` replaces
`forAnyoneIsCreatedPatchedAndSaved`; `AnnotationInfoTests.theRoundTripLosesNothing` adds a record
with a tint setting, a placeholder and an outline.

## Results

`scripts/cu-c9/swift-tests.sh`, the publish script's three runs without publishing: iOS simulator
`iPhone 17` (`8D9A9044-5872-498A-80F7-D88D9C2C4BD3`, iOS 27.2) in place, macOS through a private
consumer staged by `stage-mac-consumer.py`. Xcode 27.2 (27B52). Base is `4fd07c5f4` on the pinned
`apple-engine-fa855fc030c10b9f`; head is `a47b03f3f` on the local framework. Each cell is
`EmbedPDFTests`, `EmbedPDFModelsTests`, `EmbedPDFUITests`, counted by `swift-counts.py`.

| Check | Base `4fd07c5f4` | Head `a47b03f3f` |
|---|---|---|
| `check-swift-api-coverage.py` | exit 1, 7 errors; 882 members, 746 ported, 136 exclusions | exit 1, the same 7 (log byte-identical); 896 members, 756 ported, 140 exclusions, 0 pending |
| iOS simulator | 628, 147, 82 of 82 | 634, 147, 82 of 82 |
| macOS arm64 | 628, 147, 81 of 81 | 634, 147, 81 of 81 |
| macOS x86_64 | 628, 147, 81 of 81 | 634, 147, 81 of 81 |

At the start, `8ae5552fd`, the coverage check failed on 17: the same 7 and the 10 pending rows.
The 7 predate the catch-up (`resolve_command_text`, `page_list_calls`, `load_starts`, `wheel_by`,
`scene_key_builds`, `page_state_reads`, `settings_revision`). Base and head skip the same tests on
each destination (7 on iOS, 8 on macOS): `PointerLatencyTests`, `StageReaderDragLagTests` and their
tests, the three signature route tests (no routes address), and on macOS
`theRepositoryRootManifestExportsOnlyTheFacadeAndItsUI`.

The head column is the third run (CU-C9-D5). The first failed
`everyBuiltInToolIsANamedCase` on all three destinations (the eight unnamed tools, CU-C9-D3) and,
on iOS only, `importDownloadExportAndBothHomesUseOwnedBytes` on its 60-second limit
(`AttachmentModelTests.swift:65`), the flake both 2026-11-27 runs recorded. The second failed
`everyNamedCaseIsListed`, whose wire list in `WireValueTests.swift` lacked the same eight. All eight
new or changed tests passed in every run.

## Not run

The publish script and any release, by D-4. `EmbedPDFBindingsSmokeTests`, which exists only in
`EMBEDPDF_LOCAL_ENGINE=1` mode. The signature route tests.

## Evidence

Logs are in `tmp/cu1130/logs/CU-C9/` of the worktree `.claude/worktrees/c9-swift`; the slice logs
are in `~/repos/embed-pdf-runtime-builds/c1130-571ae44f4/apple/logs/`. sha256, first 8 hex digits.

| Check | Command | Exit | Log | sha256 |
|---|---|---|---|---|
| slices | `heavy-build.sh CU-C9 -- bash scripts/cu-c9/slices.sh . <9472117ed fork root>` | 0 | `slices.log` | `1f07efff` |
| slice exports | `slice-exports.sh <llvm-nm> <old staging> <new staging> <4 targets>` | 0 | `slice-exports.log` | `89e13cb9` |
| `APPLE_CRATES` | `cargo metadata --format-version 1 --offline \| apple-crates.py platforms/apple/apple-engine-hash.sh` | 0 | `apple-crates.log` | `fa581261` |
| framework | `build-xcframework.sh` with `LIB_ROOT`, `EMBEDPDF_NM`, `CARGO_BUILD_JOBS=8`; `package-engine-framework.sh` | 0, 0 | `build-xcframework.log`, `package.log` | `3ffb7d47`, `d36d2dc1` |
| coverage | `check-swift-api-coverage.py` at base, start, head; `coverage-counts.py` | 1, 1, 1 | `coverage-base-4fd07c5f4.log`, `coverage-start-8ae5552fd.log`, `coverage-head.log`, `coverage-counts.txt` | `8f2de6f8`, `0b8f27f8`, `8f2de6f8`, `c094725e` |
| Swift base | `swift-tests.sh ../c9-swift-base … download` | 0, 0, 0 | `base/{ios,macos-arm64,macos-x86_64}.log` | `63257f34`, `ca08383c`, `ee78bb54` |
| Swift head | `swift-tests.sh . … local` | 0, 0, 0 | `head/{ios,macos-arm64,macos-x86_64}.log` | `3840c870`, `a804551d`, `251f5e85` |
| counts | `swift-counts.py base head` | 0 | `swift-counts.txt` | `ca4376d7` |

Scripts: [`../scripts/cu-c9/`](../scripts/cu-c9/). `slices.sh`, `apple-crates.py`, `fixtures.sh`,
`stage-mac-consumer.py` and `swift-tests.sh` are copies of the 2026-11-27 scripts;
`slice-exports.sh`, `coverage-rows.py`, `coverage-counts.py` and `swift-counts.py` are new.

## Left in place

The worktree `.claude/worktrees/c9-swift` and its branch; the fork tree
`perf-compare/.work/fork/571ae44f46df1e02b06d0c2823e5370d4bd47521/` (its four stamps let
`buildFork` skip the slice builds); the slice tarballs in
`~/repos/embed-pdf-runtime-builds/c1130-571ae44f4/apple/`. Deleted: `platforms/apple/.build`
(1.6 GB), both `xcframework` directories (664 MB) and `target` (322 MB) in the worktree, and the
base worktree `.claude/worktrees/c9-swift-base`. A rerun of the head column needs
`build-xcframework.sh` again, about 13 minutes.
