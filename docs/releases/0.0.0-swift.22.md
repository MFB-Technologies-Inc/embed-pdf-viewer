The `EmbedPDF`, `EmbedPDFModels` and `EmbedPDFUI` libraries, as in `docs/releases/0.0.0-swift.21.md`, rebuilt so the API reference publishes. Nothing you call changes.

SwiftPM: `.package(url: "https://github.com/MFB-Technologies-Inc/embed-pdf-swift.git", exact: "0.0.0-swift.22")`

This release needs a new Apple engine only because the engine's identity is a hash over its Rust source, comments included. The PDFium runtime is unchanged at `e7735d392`.

## Changed

Three doc comments on the signature trust types name `trusted_certificates`, `foreign_trust`, `combine_trust` and `SignatureTrustPort::from_trust` as code instead of Rust links ([`71a43aa8b`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/71a43aa8b)). The Android API reference build treats a link it can't resolve as an error, and these four stopped the documentation site from publishing after 0.0.0-swift.21 (Pages run 51136747911).

## Validation

See Validation in `docs/releases/0.0.0-android.15.md`. The release workflow's Swift tests ran on this tree.
