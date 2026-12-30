# CU-H: what a native app does for the viewer

`ViewerHost::set_platform` takes one optional `ViewerPlatform` that opens addresses, saves files, picks files and shows
alerts. `ViewerHost::save_document` saves and waits until the app stored the file. Native signing has claims and
signatures without a field. `CU-H-D1` to `CU-H-D12` in `decisions-native.md` give the reasons.

This is the Rust side. The Swift, Kotlin and .NET packages don't pass any of it on yet.

## Where

| Subject | File |
|---|---|
| the trait, its records, its completions, its threads | `crates/epdf-viewer-host/src/platform.rs` |
| who saves for the standard commands | `crates/epdf-viewer-host/src/commands.rs` |
| claims, written and read | `crates/plugins/signature/src/ffi/claims.rs` |
| the signer with its claims | `crates/plugins/signature/src/ffi/ports.rs` |
| tests | `crates/epdf-viewer-host/tests/platform.rs`, `crates/epdf-viewer-host/tests/signature_native.rs` |

## What a native app sees change

An app that sets only the handlers it has today sees the same calls as before. To compile, it may need this:

- `LinkActivation` has the case `OpenedUri`, and `DocumentEvent` has `IdChanged`. An exhaustive `switch` needs both.
- `SignatureSignInput.field` and `SignaturePrepareInput.field` are optional.
- `SignatureVerdict` has `claimed_attributes` and `claimed_attributes_problem`, and `SignaturePrepared` has `field`.
  Only code that builds these records itself has to change.
- `set_commands_platform`, `set_signature_signer`, `sign` and `finish` have one more argument, with a default.
- The text of `unsupported` for a save or a pick that nobody does names the native ways to set one.

An app sees two changes in what happens. A `StandardCommandsPlatform` whose method throws fails its command, and the
document stays unsaved. It used to end the viewer, or on .NET to count as saved. And `ActionUiSupport` has `open_uri`,
`true` by default, for a handler that opens no addresses to say so.

## Open

`platforms/dotnet/EmbedPDF.Viewer/Ffi.cs:62` throws for a `DocumentEvent` it doesn't know, and that ends the viewer. Until
the .NET package maps `IdChanged`, `AWrongPasswordParksTheTabAndAWrongUnlockIsPermissionDenied`,
`OpeningAndClosingAreObserved` and `ALockedOpenSaysNoPasswordWasGiven` in `EmbedPDF.Viewer.Tests` fail. The other 1,234
tests that ran pass against the new library, on .NET 10 and 11, with no wrapper code changed.
`platforms/dotnet/EmbedPDF.Viewer/Plugins/Shared.Ffi.cs:132` does the same for `OpenedUri`, which only comes once a
platform is set.
