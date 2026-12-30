# CU-SW: the Swift package passes on what a native app does for the viewer

`PDFViewer.setPlatform(_:)` takes one object that opens addresses, saves files, picks files and shows alerts.
`PDFViewer.saveDocument(_:mode:)` saves and returns once the app has stored the file. Signing has claims, and needs no field.
[`decisions-swift.md`](../decisions-swift.md) gives the reasons.

## Where

All under `platforms/apple/EmbedPDF/`.

| Subject | File |
|---|---|
| the platform and `saveDocument` | `Sources/EmbedPDF/ViewerPlatform.swift` |
| claims | `Sources/EmbedPDF/Plugins/SignatureClaims.swift` |
| `sign`, `finish`, `setSigner` with claims, and `reveal` | `Sources/EmbedPDF/Plugins/Signature.swift`, `Sources/EmbedPDFModels/FormLayerModel.swift` |
| `setCommandsPlatform(_:savesFiles:)` | `Sources/EmbedPDF/Plugins/Commands.swift` |
| `submissions` | `Sources/EmbedPDF/Plugins/Form.swift` |
| tests | `ViewerPlatformTests.swift`, `SignatureClaimsTests.swift` and `ScriptOriginTests.swift` in `Tests/EmbedPDFTests/` |

The guides for links and actions, opening and saving, commands and signatures cover it. Four older samples changed because they were wrong:
`RunStandardCommands.swift` and `UploadFromACommand.swift` wrote in a detached task, so a failed write counted as saved. `DrawATextField.swift`
and `AttachAFormControl.swift` could tell a field's focus before the last one's blur.

## What an app has to change

- An exhaustive `switch` over `LinkActivation` or `DocumentEvent` needs `.openedUri` and `.idChanged` to compile.
- `SignatureSignInput.field` and `SignaturePrepareInput.field` are optional when read.
- Code that builds a `SignaturePrepared` or `SignatureVerdict` itself has new members to pass.

Two things behave differently without a change in the app. A `StandardCommandsPlatform` that throws now fails its command, and the
document stays unsaved. And addresses in actions arrive whole: `https://www.example.com` for a `www.example.com` in the PDF.

An `ActionUiHandler` that is only there to print should say `ActionUiSupport(openUri: false)` once the app sets a `ViewerURIOpener`. It takes
every address otherwise.

## Open

- `observeReportedErrors()` says `openUri failed` when the app's opener throws, without the app's own words. `failed` in
  `crates/epdf-kernel/src/platform.rs` keeps them as the cause, which `ViewerError` doesn't carry.
- `test_raw_builder_builds_all_four_explicit_fork_and_sdk_pairs` in `platforms/apple/tests/test_native_graph.py` fails, and did before
  this change. It makes no `TEST-ONLY-private-key.pem`. No workflow runs that file.
- 26 older test files still use `@testable import`. The new ones don't.
