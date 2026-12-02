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

## Final review fix wave

The whole-branch review of `c351e2e3d` found two Important gaps on the new `finish()` and four
Minors to fix before merge. All six are fixed in `c842b0598`, `c1aee041b` and `62b1b47f5`. No new
Rust-only divergence. One new public API: `FormLayerModel.sign` (Swift and Kotlin) and
`FormLayerModel.finish` (Swift), which the user's ruling on I2 asked for in the model that owns both
the form layer and the signature calls. No reader or model path signed before, so this is where it
lands; its cost is one more method per platform to keep in step with the capability.

I1, `c842b0598`. A browser `finish()` aborted by its caller still went on. The harness built its
options with `signal: None`, and the verb promise had no abort for `abort_promise` to reach. The
`finish` arm (`crates/plugins/signature/src/harness.rs:587`) now hands the plugin an
`AbortSignal` of its own and returns the promise `.with_abort(...)`, as
`crates/plugins/attachment/src/ffi.rs:234` does. `sign()` and the browser `repeat` and `duplicate`
are unchanged, as ruled. The test, `a_finish_aborted_while_the_key_is_asked_for_seals_nothing`
(`crates/epdf-web/tests/form_repeat.rs:275`), runs `finish` through `WasmKernel` with a key function
that holds, aborts the promise, answers the key anyway, and expects `operation-cancelled`, no
`signatures.*` call besides `signatures.list`, no `apply`, and `canFinish` still true. On the old
`harness.rs` it fails: the promise is still pending after 2 seconds (`{"pending":true}`), because the
stub engine cannot complete the seal the old code goes on to start.

I2, `c1aee041b`. The native form layer keeps typed text in the model, and the plugin's
`write_typing` sees only the form plugin's drafts, so signing through the capability sealed the
field's old value. `FormLayerModel.sign` and `finish`
(`platforms/apple/EmbedPDF/Sources/EmbedPDFModels/FormLayerModel.swift:226, :240`) and Kotlin's
`sign` (`platforms/android/embedpdf/models/src/main/kotlin/com/embedpdf/models/FormLayerModel.kt:326`)
await `commitDrafts()` and then sign, as the reader already does before `open` and `close`. Swift's
`finish` takes `SignatureFinishOptions?`, since a default built from the bindings' initializer does
not compile in `EmbedPDFModels`. `setDraft` is not mirrored into the plugin's `draftText`, as ruled.
The low-level `sign` and `finish` docs in `Signature.swift` and Kotlin's `Signature.kt` and both
READMEs say a host outside the model commits first. The tests open `unsigned_sigfield.pdf`, create a
text field, type `dana@example.com` into its box through the model, sign (Kotlin) or finish (Swift),
and expect the signature signed, the field's value the typed text and no draft left:
`FormLayerModelTests.finishSealsTheTextStillBeingTyped`
(`platforms/apple/EmbedPDF/Tests/EmbedPDFModelsTests/FormLayerModelTests.swift:294`) and
`FormLayerModelTest.signSealsTheTextStillBeingTyped`
(`platforms/android/embedpdf/models/src/test/kotlin/com/embedpdf/models/FormLayerModelTest.kt:379`).
The Kotlin models tests now also read `packages/engine/main/test/fixtures/signature-compat/keys`, as
the facade's tests do, for the test-only key.

Minors, `62b1b47f5`. `reports/CU-C7.md` shows `RepeatAsync(field, options, ct)` and
`FormRepeatOptions(Pages) { As }`. The two .NET coverage rows for `finish` and `can_finish` are
exclusions classified `decision`, a classification added to `scripts/check-api-coverage.py` for a
member that has an export a recorded scope decision keeps out of C#. The form controller's
`onSettingsChanged` doc names `changedKeys`. Kotlin's `repeat` doc now says what Swift's says:
cancelling throws (the caller's `CancellationException` in Kotlin), and a cancel after the engine
took the change still throws while the copies stay.

| Check | Command | Result |
|---|---|---|
| I1 test, old `harness.rs` | `scripts/final-fixes/rust.sh before wasm` with `WASM_FILTER=a_finish_aborted` | 0 passed, 1 failed (`{"pending":true}`) |
| I1 test, fixed | same, label `after` | 1 passed |
| Rust rows | `rust.sh final "fmt clippy wasm-clippy touched wasm"`, then `rust.sh final-fmt fmt` after one line wrap | fmt 0, clippy 0, wasm32 clippy 0; touched crates 476 passed, 0 failed; epdf-web wasm 76 passed, 0 failed (75 at CU-C7) |
| Kotlin `apiDump` | `cu-c8/kotlin.sh /workspaces/wt/CU-C8 final-apidump apidump` | exit 0; `models.api` gains `sign` and `sign$default` |
| Kotlin JVM, six modules | `kotlin.sh ... final2 "jvm api"` | exit 0, 1,053 tests, 0 failures, 2 skipped (1,052 before) |
| Kotlin `apiCheck` | same | exit 0 |
| .NET coverage | `check-api-coverage.py --platform csharp`; `python3 -m unittest scripts/test_check_api_coverage.py` | exit 0, 910 members (760 ported, 0 pending, 150 exclusions); unittest OK |
| Swift coverage | `check-api-coverage.py --platform swift` | exit 1, the same 7 errors as `coverage-head.log` (byte-identical) |
| Swift, macOS arm64, local framework rebuilt | `scripts/final-fixes/swift-mac.sh . tmp/cu1201/logs/final-fixes macos-arm64 -only-testing:EmbedPDFTests/BaseSuite/SignatureTests -only-testing:EmbedPDFModelsTests` | exit 0; `SignatureTests` 34 passed (3 route tests skipped), `EmbedPDFModelsTests` 181 passed |

The first Kotlin run (`kotlin-final`) failed only the new test, on the missing key fixture; the
`build.gradle.kts` line above fixed it. The framework was rebuilt from the `b1b66a3f9` slice
tarballs, staged under the scratchpad (`build-xcframework.log`, `native graph verified`,
`package-engine-framework.sh` exit 0). The iOS simulator and macOS x86_64 were not rerun.

Logs: container `/workspaces/logs/final-fixes/rust-before/wasm.log` (`d2eee74c`),
`rust-final/summary.txt` (`3fd872fa`), `rust-final-fmt/summary.txt` (`5a19e8f2`),
`dotnet/api-coverage.log` (`331e90b6`); Kotlin container `/workspaces/logs/CU-C8/kotlin-final2/summary.txt`
(`56c034a6`), `kotlin-final-apidump/summary.txt` (`f15cbf58`); Mac
`tmp/cu1201/logs/final-fixes/{build-xcframework,package,macos-arm64,coverage-swift}.log`
(`b04fe97b`, `1bcd9ef2`, `22cbd766`, `8f2de6f8`). Scripts:
[`../scripts/final-fixes/`](../scripts/final-fixes/).

## Gate fixes

The user ruled on three items at the approval gate on 2026-12-01: fix I3 of the re-review, give
Kotlin and .NET signing `finish` (D-2 revised), and accept CU-C5-D3 and CU-C6a-D3 as Rust-only
divergences. All three are in the commit that adds this section. No Rust file changed, so no new
Rust-only divergence and no Rust rerun.

A, I3. The form layer's `sign` and `finish` no longer seal after a draft that did not land. Before,
the model awaited `commitDrafts()`, dropped what each commit returned, and signed: text the form
refused went to `lastRejection`, a failed write stayed a draft and went to `error`, and the
document was sealed with the old value. The plugin's own `sign` refuses that case through
`require_typing_written` (`crates/plugins/signature/src/write/sign.rs:226`). Each commit now returns
what it could not write, and a private `commitAll()` collects those for every commit it waits on
(`platforms/apple/EmbedPDF/Sources/EmbedPDFModels/FormLayerModel.swift:222`,
`platforms/android/embedpdf/models/src/main/kotlin/com/embedpdf/models/FormLayerModel.kt:323`).
`commitBeforeSigning()` (`FormLayerModel.swift:245`, `FormLayerModel.kt:354`) throws before the
capability is called: a failed write rethrows that write's `PDFError` or `PdfException`, and refused
text throws `invalid-input` with the plugin's message, "the form refuses what is typed in 'email';
nothing is signed". The failed write wins when both happen, as `write_typing`'s `?` comes before the
refusal check upstream. Both `finish` paths throw rather than return `.incomplete`: the model has
the field's name but not the `FormField` record `Incomplete` carries, and a throw is the shape
`sign` already uses. The cost is that a host reading `finish`'s result sees a refused draft as an
error, not in `invalid`. `commitDrafts()` keeps its signature. A Kotlin commit whose job was
cancelled mid-write counts as a failed one (`operation-cancelled`). Kotlin `sign`'s doc now says
what happens to a refused draft (the re-review's minor), and both READMEs say it too.

The tests make the write fail without closing the viewer: the field is deleted through
`FormCapability.delete` after the page is loaded, so the model still holds its box and the write
finds no field. Text is refused by giving `email` a date format under `FormValidation.scripts`.
Swift: `aRefusedDraftSignsNothing(finishing:)` and `aFailedDraftWriteSignsNothing(finishing:)`
(`platforms/apple/EmbedPDF/Tests/EmbedPDFModelsTests/FormLayerModelTests.swift:367, :392`), each
run for `sign` and for `finish`. Kotlin: `aRefusedDraftSignsNothing` and
`aFailedDraftWriteSignsNothing` (`platforms/android/embedpdf/models/src/test/kotlin/com/embedpdf/models/FormLayerModelTest.kt:500, :520`),
each looping over `sign` and `finish`. Every case checks the error, that nothing is signed and that
`canFinish` is still true; the refused case checks `lastRejection`, the failed case checks that
`error` is the thrown error and the draft is kept. On the old code each case signs, so each would
fail; that is from reading the old path, not from a before run.

B, D-2 revised. Kotlin gets `SignatureCapability.finish(options, signer)` and `canFinish()`
(`platforms/android/embedpdf/embedpdf/src/main/kotlin/com/embedpdf/Signature.kt:328`), with type
aliases for `SignatureFinishOptions`, `SignatureFinishLock` (`Without`, `Fields`) and
`SignatureFinishResult` (`Signed`, `Incomplete`), and `FormLayerModel.finish`
(`FormLayerModel.kt:391`), which commits first with the I3 behaviour. Cancellation is `sign`'s:
`callCancellable`, the caller's `CancellationException`. .NET gets `FinishAsync(options, signer,
ct)` and `CanFinishAsync(ct)` (`platforms/dotnet/EmbedPDF.Viewer/Plugins/Signature.cs:186, :194`)
with hand-written `SignatureFinishOptions`, `SignatureFinishLock` and `SignatureFinishResult`
records in `Signature.Types.cs`, their converters in `Signature.Ffi.cs`, XML docs, and 96 lines in
`PublicAPI.Unshipped.txt` taken from the analyzer's RS0016 list. `SignatureMode.Finish`'s doc now
points at `FinishAsync`. The coverage rows for `finish` and `can_finish` are ported in both
manifests: Kotlin's two `phase-2-finish` rows and .NET's two `decision` exclusions. No row is
classified `decision` now; the classification stays in `scripts/check-api-coverage.py`.

Tests, mirroring Swift's `SignatureTests`: `finishListsAMarklessFieldThenSealsIt` (incomplete with
the markless field missing, then signed, `canFinish` true then false),
`finishWithoutAKeyThrowsInvalidInput`, and `aFinishCancelledWhileTheSignerIsHeldSealsNothing`, in
`platforms/android/embedpdf/embedpdf/src/test/kotlin/com/embedpdf/SignatureTest.kt:46, :65, :80` and
`platforms/dotnet/EmbedPDF.Viewer.Tests/SignatureTests.cs:143, :163, :180`. Kotlin adds
`finishCancelsWhenTheCallerIsCancelled` (`SignatureTest.kt:376`) and .NET adds `FinishAsync` to
`EveryCancellableMemberCancelsBeforeItStarts`. The Kotlin model also gets
`finishSealsTheTextStillBeingTyped` (`FormLayerModelTest.kt:417`).

The first Kotlin run failed the held-cancel test: the signature was sealed. Kotlin's cancel is
cooperative. `bridgedCancellable` fires the kernel's cancel token only when the cancelled caller's
coroutine next runs, and the test answered the signer on the same `runBlocking` loop before that.
The test now yields once between the cancel and the answer, and the `finish` doc says the cancel
reaches the call when the caller's coroutine next runs on its dispatcher. Swift
(`withTaskCancellationHandler`) and .NET (token registration) fire at once and need no yield. A
Kotlin signer that answers on another thread in that window still gets its signature sealed; that
is the facade's existing cancellation model, shared by `sign`, not something this change adds.

C. `decisions.md` records that the user accepted CU-C5-D3 and CU-C6a-D3 as Rust-only divergences
on 2026-12-01, and D-2 now says the user revised it at the gate.

| Check | Command | Result |
|---|---|---|
| .NET PublicAPI | `scripts/gate-fixes/dotnet.sh api1 "host api"` | first build exit 1 on RS0016 only, 96 added, 0 removed; second build exit 0, 0 warnings |
| .NET builds | `dotnet.sh gate1 "build test coverage"`, `build` row | `EmbedPDF.Viewer` and `EmbedPDF.Viewer.Tests` exit 0, 0 warnings, 0 errors |
| .NET `EmbedPDF.Viewer.Tests`, linux-arm64 | `test` row | net10.0 and net11.0 each 1,181 passed, 4 skipped of 1,185, 0 failed (1,178 at CU-C7 fix round 1) |
| C# coverage | `coverage` row | exit 0, 910 members (762 ported, 0 pending, 148 exclusions); unittest OK |
| Kotlin coverage and `apiDump` | `cu-c8/kotlin.sh /workspaces/wt/CU-C8 gate1 "coverage apidump jvm api"` | coverage exit 0, 903 members (760 ported, 0 pending, 143 exclusions); unittest exit 0; `apiDump` adds `canFinish`, `finish`, `finish$default` to `embedpdf.api` and `finish`, `finish$default` to `models.api` |
| Kotlin JVM, first run | same, `jvm` row | exit 1: 1,060 tests, 1 failure (`aFinishCancelledWhileTheSignerIsHeldSealsNothing`, above), 2 skipped |
| Kotlin JVM and `apiCheck`, after the yield | `kotlin.sh ... gate2 "coverage jvm api"` | exit 0; 1,060 tests, 0 failures, 2 skipped (1,053 before; `models` 217); `apiCheck` exit 0 |
| Swift coverage | `check-api-coverage.py --platform swift` | exit 1, the same 7 errors, byte-identical to `final-fixes/coverage-swift.log` |
| Swift, macOS arm64, local framework rebuilt | `final-fixes/swift-mac.sh . tmp/cu1201/logs/gate-fixes macos-arm64 -only-testing:EmbedPDFTests/BaseSuite/SignatureTests -only-testing:EmbedPDFModelsTests` | exit 0; `SignatureTests` 34 passed, `EmbedPDFModelsTests` 183 passed (181 before; the two new tests run 2 cases each) |
| Rust fmt, clippy, touched crates | not rerun | no Rust file changed since `rust-final` |

The framework was rebuilt from the `b1b66a3f9` slice tarballs (SHA256SUMS checked), staged under
the scratchpad, with `EMBEDPDF_NM` Rust 1.100.0's `llvm-nm` (`build-xcframework.log`, `native graph
verified`, `package-engine-framework.sh` exit 0), then deleted with `platforms/apple/.build` and
`target`. The iOS simulator and macOS x86_64 were not rerun.

Logs: container `/workspaces/logs/gate-fixes/dotnet-api1/summary.txt` (`e94f378f`),
`dotnet-gate1/summary.txt` (`f4e6fca6`), `dotnet-gate1/viewer-test.log` (`291f2e42`); Kotlin container
`/workspaces/logs/CU-C8/kotlin-gate1/summary.txt` (`c1622786`), `kotlin-gate2/summary.txt` (`eeeea8c7`); Mac
`tmp/cu1201/logs/gate-fixes/{build-xcframework,package,macos-arm64,coverage-swift}.log`
(`538ec16a`, `1620ae30`, `beedb8a7`, `8f2de6f8`). Scripts: [`../scripts/gate-fixes/`](../scripts/gate-fixes/)
and [`../scripts/final-fixes/swift-mac.sh`](../scripts/final-fixes/swift-mac.sh).
