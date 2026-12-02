# CU-C8: Swift on the Mac

`research/catchup-2026-12-01-swift`, cut from `research/catchup-2026-12-01-platforms` at
`7cea147b0`, gives Swift D-1's `forms.repeat` and D-2's `finish()`. All three Swift runs pass at
head: 641 `EmbedPDFTests` and 180 `EmbedPDFModelsTests` on the iOS simulator, macOS arm64 and macOS
x86_64, where `8981b9b5d` passes 634 and 179. The difference is the eight new tests. The coverage
check fails on the same 7 members as at `8981b9b5d`, byte for byte, and the 4 rows CU-C7 left
pending are mapped. The native form layer from #62 shows a field repeated as boxes on every page
with no change (CU-C8-D8). One piece of CU-C7's hand-off was not yet done: the uniffi
`SignatureHandle` had no `finish` or `can_finish`, so this job added them in Rust first
(CU-C8-D2). No new Rust-only divergence. Decisions are in
[`../decisions/CU-C8.md`](../decisions/CU-C8.md).

## Commits

| Commit | Summary |
|---|---|
| `0fa0d2ade` | uniffi: `SignatureHandle::finish` and `can_finish`, `SignatureFinishOptions`, `SignatureFinishLock`, `SignatureFinishResult`; `FormField::from_json` public; a decode test in `crates/plugins/signature/src/ffi/records.rs` and two native-engine tests in `crates/epdf-viewer-host/tests/viewer_host.rs` |
| `1a64de4d9` | `Form.swift`: `repeat(_:options:)`, `canRepeat(_:)`, four aliases; `Signature.swift`: `finish(_:with:)`, `canFinish()`, three aliases; `swift-api-coverage.json` |
| `4f10b77bf` | `FormRepeatTests.swift`; four `SignatureTests`; `FormLayerModelTests.aFieldRepeatedAsBoxesGetsABoxOnEveryPage`; `FormTests.swift:88` binds `.checkbox`'s third value |
| the docs commit | this report, `decisions/CU-C8.md`, the ledger, `scripts/cu-c8/` |

## Swift API added

```swift
FormCapability.repeat(_ field: FormFieldRef, options: FormRepeatOptions) async throws(PDFError) -> FormRepeatResult  // @discardableResult
FormCapability.canRepeat(_ field: FormFieldRef) async throws(PDFError) -> Bool
SignatureCapability.finish(_ options: SignatureFinishOptions = SignatureFinishOptions(), with signer: (any SignatureSigner)? = nil) async throws(PDFError) -> SignatureFinishResult
SignatureCapability.canFinish() async throws(PDFError) -> Bool
```

Aliases: `FormRepeatOptions`, `FormRepeatPages`, `FormRepeatAs`, `FormRepeatResult`,
`SignatureFinishOptions`, `SignatureFinishLock`, `SignatureFinishResult`. `repeat` has no default
for its options and `FormRepeatOptions` none for `pages`, so the pages are always named, as CU-C7's
fix round 1 made .NET (CU-C8-D5). `has_values_list` on `.checkbox` and `.radio` arrives through the
generated `FormFieldDetail`; the source break is the extra associated value.

## Tests

| Where | Tests | What they prove |
|---|---|---|
| `crates/plugins/signature/src/ffi/records.rs` | 1 unit | an `incomplete` answer decodes its fields and refused values, an unknown status is `InvalidState`, and the options reach the plugin with `Without` as `Some(None)` and a left-out lock as `None` |
| `crates/epdf-viewer-host/tests/viewer_host.rs` | 2 | on `unsigned_sigfield.pdf` through PDFium: a markless field is `Incomplete` with that field missing and nothing signed, then signed once a mark is drawn, `can_finish` true then false; a required empty text field is `Incomplete` with only it missing, then signed once filled |
| `FormRepeatTests.swift` | 3 | Kotlin's and .NET's cases: a text field repeated as boxes onto all 6 pages of `report.pdf` and undone to 1 widget; an image field repeated as fields onto pages 2 and 3; `canRepeat` false and `invalid-input` for a signature field; a created radio's `hasValuesList` false |
| `SignatureTests.swift` | 4 | the two native-engine cases above (the second with the signer passed to the call), `invalid-input` with no key and nothing signed, and a cancelled `finish` |
| `FormLayerModelTests.swift` | 1 | the started model, every page of `report.pdf` loaded, a text field repeated as boxes: one item of the field per page, each its own widget; text committed in the last page's box is the field's value |

## Results, base against head

Base is `8981b9b5d` in `.claude/worktrees/c7-base-mac` on the pinned `apple-engine-2cd1bce46da85ad5`;
head is `4f10b77bf` on the local framework (CU-C8-D7). `scripts/cu-c8/swift-tests.sh`, the publish
script's three runs without publishing: iOS simulator `iPhone 17`
(`8D9A9044-5872-498A-80F7-D88D9C2C4BD3`) in place, macOS through a consumer staged by
`stage-mac-consumer.py`. Xcode 27.2 (27B52). Each Swift cell is `EmbedPDFUITests`,
`EmbedPDFTests`, `EmbedPDFModelsTests`, counted by `swift-counts.py`.

| Check | Base `8981b9b5d` | Head |
|---|---|---|
| `check-swift-api-coverage.py` | exit 1, 7 errors; 896 members, 756 ported, 140 exclusions | exit 1, the same 7 (log byte-identical); 903 members, 760 ported, 143 exclusions, 0 pending |
| iOS simulator | 105, 634, 179, all passed (second run) | 105, 641, 180, all passed |
| macOS arm64 | 104, 634, 179, all passed | 104, 641, 180, all passed |
| macOS x86_64 | 104, 634, 179, all passed | 104, 641, 180, all passed |
| `cargo +1.100.0 fmt --check`, `clippy --all-targets -D warnings`, form, signature and viewer-host crates with `uniffi` | | exit 0, 0 |
| touched crates (`epdf-plugin-form`, `epdf-plugin-signature`, `epdf-viewer-host`, `epdf-ffi`, uniffi features) | | 475 passed, 0 failed |
| `cargo test --workspace --no-fail-fast` | 3,801 passed, 0 failed, 2 ignored (CU-C7 head) | 3,804 passed, 0 failed, 2 ignored |

At `7cea147b0` the coverage check failed on the same 7 with 4 rows pending (CU-C7). The 7 predate
the catch-up (`resolve_command_text`, `page_list_calls`, `load_starts`, `wheel_by`,
`scene_key_builds`, `page_state_reads`, `settings_revision`). Base and head skip the same tests on
each destination (10 skip lines on iOS, 11 on macOS): `PointerLatencyTests`,
`StageReaderDragLagTests`, the three signature route tests, and on macOS
`theRepositoryRootManifestExportsOnlyTheFacadeAndItsUI`.

The base iOS column is its second run. The first failed
`importDownloadExportAndBothHomesUseOwnedBytes` on its 60-second limit
(`AttachmentModelTests.swift:65`), the flake the 2026-11-27 and 2026-11-30 runs
recorded; it ran while the container built and tested the Rust rows. Head passed in its first run on all three destinations.

## Slices and framework

| Target | Build | `libembedpdf.a` sha256 |
|---|---|---|
| `ios-arm64` | 91 s | `584e0bd45e3e30dbf160cdb91bbd05330f719349d7bd7ed6ea4454a9e31b4485` |
| `ios-sim-arm64` | 87 s | `af98bb50c09932cc3717448f1ec16268b5f465881eab9554880e6a51f469883b` |
| `darwin-static-arm64` | 61 s | `b0ce4f36c492c92b26a03979a8872007a73b5e7ab3b3c695b3de1a4ab44de856` |
| `darwin-static-x64` | 50 s | `7c1a1dc02a71c566ddfebe6a63218b4c78b764be89bcbede909363d0ee6d4533` |

`slice-exports.sh` with Rust 1.100.0's `llvm-nm`: every archive exports 605 `EPDF` and 433 `FPDF`
names, the `571ae44f4` set plus `EPDFForm_HasFieldValuesList` and nothing else. The tarballs and
`SHA256SUMS` are in `~/repos/embed-pdf-runtime-builds/c1201-b1b66a3f9/apple/`.
`build-xcframework.sh` (`LIB_ROOT` the new staging root, `EMBEDPDF_NM` that `llvm-nm`,
`CARGO_BUILD_JOBS=8`) took 13 min 39 s and printed `native graph verified`;
`package-engine-framework.sh` wrote `EmbedPDFBindings.xcframework.zip`, 119,561,718 bytes, SwiftPM
checksum `aa38ffd0b12324b7707ae534ba9ae644e27565b2e8784852d9e799f777b65e19`.
`apple-engine-hash.sh` gives `1fb0d28e6ba54c06` at head (`2cd1bce46da85ad5` at base), the engine
CU-C9 would publish. `apple-crates.py` finds `APPLE_CRATES` complete: none missing, none extra.

## Not run

The publish script and any release (D-3). `EmbedPDFBindingsSmokeTests`, which exists only in
`EMBEDPDF_LOCAL_ENGINE=1` mode. The signature route tests. No Swift test calls `finish` with a lock
or a certification; the Rust decode test covers how those cross.

## Evidence

Mac logs are in `tmp/cu1201/logs/CU-C8/` of `.claude/worktrees/c8-swift` (untracked); slice logs
in `~/repos/embed-pdf-runtime-builds/c1201-b1b66a3f9/apple/logs/`; container logs in
`/workspaces/logs/CU-C8/`. sha256, first 8 hex digits.

| Check | Log | sha256 |
|---|---|---|
| slices | `slices.log` | `d308e3c3` |
| slice exports | `slice-exports.log` | `8d1a74f3` |
| framework | `build-xcframework.log`, `package.log` | `107ee887`, `122b3716` |
| coverage | `coverage-base-8981b9b5d.log`, `coverage-head.log`, `coverage-counts.txt` | `8f2de6f8`, `8f2de6f8`, `a4afb43a` |
| Swift base | `base/{ios,macos-arm64,macos-x86_64}.log`, `base2/ios.log` | `4dc87a09`, `86f74173`, `9771241c`, `ca4c9d30` |
| Swift head | `head/{ios,macos-arm64,macos-x86_64}.log` | `6ba1cd83`, `33b9c900`, `2192eb55` |
| Rust | `rust-head4/{summary.txt,touched.log,workspace.log,clippy.log}` | `6c3cd4f2`, `2646c0a0`, `09d5ebf9`, `4ebcaf40` |

Scripts: [`../scripts/cu-c8/`](../scripts/cu-c8/). `slices.sh`, `swift-tests.sh`, `fixtures.sh`,
`stage-mac-consumer.py`, `swift-counts.py`, `coverage-counts.py` and `apple-crates.py` are copies
of the 2026-11-30 CU-C9 scripts; `slice-exports.sh` expects the one new export; `coverage-rows.py`
maps this job's four rows; `sync.sh`, `env-c8.sh` and `rust.sh` follow CU-C7's.

## Left for CU-C10

The host worktree `.claude/worktrees/c8-swift` and its branch, `/workspaces/wt/CU-C8` and its
branch in the container, the fork tree `perf-compare/.work/fork/b1b66a3f957ba1f3a70130d5d5b7770a020be7d5/`,
the slice tarballs (CU-C9 needs them), the fixtures `fixtures.sh` copied into
`.claude/worktrees/c7-base-mac` (untracked). Deleted: `platforms/apple/.build`, both `xcframework`
directories and `target` in the worktree. A rerun of the head column needs `build-xcframework.sh`
again, about 14 minutes.

## Fix round 1

After review: one Important finding with its Minor test gap, and a request for evidence on the other
bindings.

I1 and M1, `242356d33`. A cancelled `finish` did nothing once it had started.
`SignatureFinishOptions::into_core` left `signal: None`, and the plugin's `verb` promise has no abort
handler, so a `CancelToken` fired while the signer was held (a PIN prompt) changed nothing and the
signing still sealed. `SignatureHandle::finish` now runs the call through `epdf_ffi::signalled`, as
the form's `repeat` does (`crates/plugins/form/src/ffi.rs:2276`), and the plugin's `finish()` sees
the abort on the signal it already watches. The old Swift cancel test cancelled before the call
reached the kernel, so it couldn't see this. The new tests hold the signer, cancel, then answer the
signer anyway: `a_finish_cancelled_while_the_signer_is_held_seals_nothing` in
`crates/epdf-viewer-host/tests/viewer_host.rs`, and
`SignatureTests.aFinishCancelledWhileTheSignerIsHeldSealsNothing` in Swift. Each expects
`operation-cancelled`, no signed field, nothing pending and `canFinish` still true. Before the fix
the Rust test failed with `unwrap_err()` on `Ok(Signed { … })` (`fix1/before.log`); after it, it
passes (`fix1/after.log`). `sign()` and the browser harness have the same gap and were not changed,
as the review asked.

C1. The new records build in the Kotlin and .NET bindings, with no public API change in either.
In the amd64 container `cu-c7-x64-1201` on `/workspaces/wt/CU-C8`,
`scripts/cu-c8/kotlin.sh /workspaces/wt/CU-C8 fix1 "context jvm api"` regenerated the Kotlin
bindings (`epdf_plugin_signature.kt` now has `SignatureFinishResult`) and compiled and tested every
module. In the arm64 container, `scripts/cu-c8/dotnet-bindings.sh dotnet-fix1` built
`epdf-viewer-host`, ran `generate-bindings.sh` (`Generated/epdf_plugin_signature.cs` has 21 mentions
of `SignatureFinishResult`) and built `EmbedPDF.Viewer` with its PublicAPI analyzer and
`EmbedPDF.Viewer.Tests`. Neither `embedpdf.api` nor `PublicAPI.Unshipped.txt` changed.

| Check | Command | Result |
|---|---|---|
| Rust, before the fix | `cargo test -p epdf-viewer-host --test viewer_host a_finish_cancelled` | 0 passed, 1 failed |
| Rust, after | same | 1 passed |
| Rust rows | `rust.sh fix1-final workspace` | fmt 0, clippy 0; touched crates 476 passed, 0 failed; workspace 3,805 passed, 0 failed, 2 ignored |
| Kotlin bindings | `test-command-context.sh` (context row) | exit 0, 1 of 1 |
| Kotlin JVM, six modules | `jvm` row | exit 0, 1,052 tests, 0 failures, 2 skipped (CU-C7's `kotlin-head` count; `SignatureRoutesTest` skips without `node_modules`) |
| Kotlin `apiCheck` | `api` row | exit 0 |
| .NET | `host-build`, `generate-bindings`, `viewer-build`, `tests-build` | exit 0, 0, 0, 0; 0 warnings, 0 errors in each build |
| Swift `SignatureTests`, macOS arm64, local framework rebuilt | `xcodebuild test … -only-testing:EmbedPDFTests/BaseSuite/SignatureTests` in a consumer staged by `stage-mac-consumer.py` | exit 0, 34 tests passed, the 3 route tests skipped |

Logs: container `/workspaces/logs/CU-C8/fix1/{before,after}.log` (`476212d8`, `3ff69726`),
`rust-fix1-final/summary.txt` (`8551c037`), `dotnet-fix1/summary.txt` (`4688eee5`),
`kotlin-fix1/summary.txt` (`9ecb3935`); Mac `tmp/cu1201/logs/CU-C8/fix1/macos-arm64-signature.log`
(`56b446b6`). The framework was rebuilt for this run (`fix1/build-xcframework.log`, `native graph
verified`) and deleted after it.
