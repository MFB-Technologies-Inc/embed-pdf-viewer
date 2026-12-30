# CU-KT: the Kotlin wrapper

An Android app can now give the viewer a `ViewerPlatform`, save a document through its own code with `saveDocument`, state claims in
a signature and sign without a field. The whole Android gate passes, and the script test ran on an emulator with a real
JavaScript engine. `CU-KT-D1` to `CU-KT-D12` in `decisions-kotlin.md` give the reasons.

## What is new

| Subject | Kotlin | Test |
|---|---|---|
| addresses, files and messages | `PdfViewer.setPlatform`, `ViewerUriOpener`, `ViewerFileSaver`, `ViewerFilePicker`, `ViewerAlertPresenter` in `ViewerPlatform.kt` | `ViewerPlatformTest`, `PdfReaderTest` |
| saving until the app stored the file | `PdfViewer.saveDocument` | `ViewerPlatformTest` |
| claims | `SignatureClaims.kt`, and `claims` on `sign`, `finish` and `setSigner` | `SignatureClaimsTest` |
| signing without a field, `reveal` | `Signature.kt` | `SignatureClaimsTest` |
| submits of a form | `FormCapability.observeSubmits` | `FormTest` |
| the new cases | `DocumentEventIdChanged` in `Exports.kt`, `LinkActivationOpenedUri` in `Link.kt` | `ViewerPlatformTest` |

`ViewerFileSaver.saveFile` returns a `SaveOutcome`: `SAVED`, or `CANCELLED` when the user cancels. Whatever it throws fails the save.

Three bugs are fixed. Half a surrogate pair in an app's error or in a picked file's name no longer ends the app or leaves a call unanswered. A cancelled `prepareSignature` gives the signing up instead of leaving it pending. The form hears of a
box's blur before the next box's focus, whatever order Compose reports them in.

The guides and samples say what `reports/CU-ID.md` lists for Android. `permissions.md` also said that every open throws without a
`userId`; `PdfReaderModel` ends in `Phase.Failed` instead.

## For the release notes

- A `when` over `DocumentEvent` or `LinkActivation` that has no `else` needs the new case.
- `SignatureSignInput.field` and `SignaturePrepareInput.field` are nullable when read back.
- Code that builds `SignaturePrepared` or `SignatureVerdict` itself has new members to fill in.
- `sign`, `finish`, `setSigner` and `setCommandsPlatform` have one more argument with a default. Source compiles unchanged. The JVM
  signatures of `sign` and `finish` changed, so code compiled against the last release that calls them has to be compiled again.
- Java callers of `sign` and `finish` have to pass the new argument, `null` for no claims, because Kotlin's defaults don't reach
  Java. `setSigner` and `setCommandsPlatform` have overloads without it.
- A `StandardCommandsPlatform` that throws fails its command. It used to end the viewer.
- `DocumentEventIdChanged` can come before `DocumentEventOpened`.

## Checked

`PROFILE=dev bash platforms/android/build-aar.sh test` runs 1,361 tests: 1,359 pass and two skip themselves, `PointerLatencyTest`
without `EMBEDPDF_LATENCY=1` and `SignatureRoutesTest` without a built `packages/core/signature/dist`. `apiCheck` passes on the
regenerated dumps, and so do the coverage check (923 members) and `docs.sh` (446 fences in 29 guides).

`DeviceSandboxTest`, six tests, passes on an arm64 emulator with API level 37. Its new test runs `app.alert` and `print()` with a document's
and a person's origin. The JVM test of alerts uses a scripted engine, because the sandbox exists only on a device.

## Open

- An exception from `openUri` or `alert` is reported as `openUri failed` or `alert failed`. `Platform::failed` in
  `crates/epdf-kernel/src/platform.rs` has the app's text only as the cause, which the native error doesn't carry.
- The other device tests compile and were not run. No physical device ran any.
- The pages under `docs/content/native` and `website/src/content/docs/native` have the old text until the release step.
