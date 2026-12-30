# CU-NET: the .NET wrapper

The .NET package passes on what CU-H gave the Rust side: a viewer platform, a save that waits for the app, claims, signing
without a field and the smaller additions. It also stops ending the viewer for a document event it doesn't know.
`CU-NET-D1` to `CU-NET-D10` in `decisions-dotnet.md` give the reasons.

## Where

| Subject | File, under `platforms/dotnet/` |
|---|---|
| the platform and its parts, `SetPlatform` | `EmbedPDF.Viewer/Platform.cs` |
| `SaveDocumentAsync`, dropped unknown events | `EmbedPDF.Viewer/PdfViewer.cs` |
| `DocumentEvent.IdChanged`, `LinkActivation.OpenedUri` | `EmbedPDF.Viewer/Ffi.cs`, `EmbedPDF.Viewer/Plugins/Shared.Ffi.cs` |
| claims, written and read | `EmbedPDF.Viewer/Plugins/Signature.Claims.cs` |
| a failed `SaveFile`, `savesFiles` | `EmbedPDF.Viewer/Plugins/Commands.cs` |
| the `Alert` row, `ActionUiSupport.OpenUri` | `EmbedPDF.Viewer/Plugins/Actions.Types.cs` |
| `ObserveSubmits`, `RevealAsync`, `SyncDrop.AuthorId` | `EmbedPDF.Viewer/Plugins/Form.cs`, `Signature.cs`, `Sync.cs` |
| tests | `EmbedPDF.Viewer.Tests/PlatformTests.cs`, `SignatureClaimsTests.cs`, `ScriptOriginTests.cs` |

`ScriptOriginTests.cs` runs on the Jint engine, and has upstream's two new prelude tests.

## What an existing app sees change

- A `SaveFile` that throws fails its command, and the document stays unsaved. It was logged, and counted as saved.
- `DocumentEvent.IdChanged` arrives for an open from bytes. `LinkActivation.OpenedUri` comes only once a platform is set.
- `SignatureSignInput.Field` and `SignaturePrepareInput.Field` are nullable. Code that reads one gets a nullable warning,
  which stops a build that treats warnings as errors.
- An `annotations:*:self` scope without an `Identity` makes the open throw `invalid-input`.
- UI handlers stack. A second `SetUiHandlerAsync` used to replace the first, and now goes before it: what it leaves out goes
  to the first, which is back when the second is unregistered.
- `OpenSequence.Auto` also starts when the Stage first shows a page. It used to wait for a UI handler or a click, so a
  handler installed later than that misses what the opening asks for.

## Guides

`docs/articles/` covers the new members, and has the corrections that `CU-ID.md` lists for .NET. `print-on-open` has a
handler of its own, which also prints what an opening script asks for. The text box sample told the form its blur after
the next box's focus while it wrote the value. It tells it first now. The generated website pages are unchanged, and need
a new run after the release.

## Tests

Linux arm64, .NET 10 and 11 each: 1,290 passed and 5 skipped in `EmbedPDF.Viewer.Tests`, 169 passed and 1 skipped in
`EmbedPDF.Models.Tests`, 36 passed in `EmbedPDF.Tests`. The API check accounts for 946 members, and the docs build has no
warning. The `osx-arm64` and `osx-x64` rows did not run, nor did `linux-x64`, `win-x64`, a packaged consumer or a NativeAOT
publish.

## Open

- `has_unsaved_changes` isn't exported (`crates/epdf-viewer-host/src/lib.rs:892`), so an app can't ask, and no .NET test
  can assert that a failed save leaves the document unsaved. They assert the failure and that a later save works.
- An `OperationCanceledException` from `SaveFileAsync` counts as the user's cancel, also when the app's own time limit threw
  it. The guide and the API comment say to throw a `TimeoutException`. The code can't tell the two apart.
- The kernel's report of a failed opener or alerter drops the app's message (`CU-NET-D4`).
