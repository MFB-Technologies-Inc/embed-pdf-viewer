The `EmbedPDF`, `EmbedPDFModels` and `EmbedPDFUI` libraries, caught up with upstream `embedpdf/embed-pdf-viewer` `401af2f8db`. Annotation sync gains a server order, offline storage and a viewer-level connection, and signature validation gains scoped trust, one verdict for the whole document and policy version 8. Everything in `docs/releases/0.0.0-swift.20.md` still applies except as below.

SwiftPM: `.package(url: "https://github.com/MFB-Technologies-Inc/embed-pdf-swift.git", exact: "0.0.0-swift.21")`

This release needs a new Apple engine. The PDFium runtime moves from the runtime fork's `97f36fbb2` to `e7735d392`, its merge of upstream runtime `2efde111cd` (upstream #1272), which takes PDFium from `5eeb6e4bd` to `fb13be4ab` (2026-12-18). One export is added, `FPDF_SetEntropySource`; none is removed or changed. A file that ends at `%%EOF` with no line ending now signs.

## Breaking changes from 0.0.0-swift.20

`open`'s `sync:` takes an `OpenSync?`, not a `Bool`, with no shim (D-4, [`740385858`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/740385858)). Write `sync: .client` where you wrote `sync: true`, and leave it out, or pass `nil`, for no sync. `.server` is new.

`PDFViewer.sync(for:)` is `async throws(PDFError)` and returns the enum `DocumentSync`: `.disabled`, `.client(ClientDocumentSync)` or `.server(ServerDocumentSync)`. It asks the document for its order, so it needs `try await` and a `switch`. `clientSync(for:)` and `serverSync(for:)` skip the question when you know the order; their calls throw `wrongSyncOrder` on a document of the other one. `observeChanges()` and an author-checked `apply` are on `ClientDocumentSync`.

```diff
-let info = try await viewer.open(data, sync: true)
-let sync = viewer.sync(for: info)
+let info = try await viewer.open(data, sync: .client)
+let sync = viewer.clientSync(for: info)
```

A `nil` scope no longer means every permission (P-7, [`48fb15674`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/48fb15674), [`840e85c4a`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/840e85c4a)). A viewer or an open without a scope gets the engine's `DEFAULT_LOCAL_SCOPE`, as upstream does: what the file's permission flags allow, plus what no flag governs (downloading, importing annotations and form data, form scripts and submit, certifying, and setting any group). An unprotected PDF still allows everything. A protected one now keeps its restrictions, so an app that opened protected files with no scope and edited them must pass `["*"]` to keep doing so.

`SignatureEvent.validated` has a second associated value, the `SignatureDocumentVerdict` (see Added). A pattern `case .validated(let verdicts)` becomes `case .validated(let verdicts, _)`.

`SignatureVerdict` has ten new members (see Added), and its memberwise initializer takes them in the generated order, so a test or preview that builds a verdict by hand needs its arguments rewritten. `SignatureTimestampVerdict` grows the same way, by six.

A listed self-signed certificate that isn't a certificate authority now reads trusted (upstream #1276). In 0.0.0-swift.20 a document signed with such a certificate, listed in your `TrustAnchors`, read untrusted.

## Added

Server-ordered sync ([`3d4985916`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/3d4985916), [`740385858`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/740385858)). A document opened with `sync: .server` holds each local edit as a submission until your server answers it. `ServerDocumentSync` has `pending()`, `answer(_:)` and `observePending()`, and its `apply` without an author takes the server's rows as they are. A refused edit goes back to the server's row, at its place in the undo stack.

Offline storage ([`cd9f0eb18`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/cd9f0eb18)). Pass an `any SyncStorage` as `open`'s `syncStorage:` and each committed edit is stored before the edit's call returns; a reopen restores what the server hasn't answered. `ServerDocumentSync.recovery()` gives a `SyncRecovery` with `status()`, `retry()`, `downloadCopy()` and `failures()`. Storage needs a server order and `ViewerConfigBuilder.identity(_:)`. No storage ships with the package: you write it against the two protocols.

A viewer-level connection ([`79970d091`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/79970d091)). `ViewerConfigBuilder.sync(_:connect:)` takes an order and a closure the viewer calls for each document it opens, before the document's plugins see it. `annotationNamePrefix(_:)` sets the prefix of new annotations' names. `ClientDocumentSync.observeSends()` streams the sends a close waits for; answer each `SyncSend` with `sent()` or `failed(_:)`, since an unanswered one holds the close up to its 10-second deadline. Under server order the close doesn't wait for your handlers, so keep the transport open until the connection's cleanup runs. `PDFError.Code` gains 17 codes for sync and storage.

Signature policy version 8 ([`ff0b44cf7`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/ff0b44cf7), [`d2dc0afe2`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/d2dc0afe2)). `SIGNATURE_POLICY_VERSION` moves from 6 to 8 (upstream #1282), and signature analysis reports `policyVersion` 8. Revocation data added after a document timestamp, and objects equivalent to existing ones added with it, no longer count against an earlier signature: its later changes stay permitted. A later page rotation is still forbidden. A timestamp's own revision counts as evidence when later validation data follows it.

A security store holds at most 2,000 entries of one kind (upstream #1280, [`3934e54de`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/3934e54de), [`97bc8634b`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/97bc8634b)). Past that, reading the store or `addValidationInfo` fails with `PayloadTooLarge` and details `{ limit, max: 2000, value }` before any entry is decoded, and a refused batch writes nothing. Validation doesn't fail on such a file: it leaves the signer and both kinds of timestamp unchecked. The search for a certificate's issuers has fixed limits too.

Trust ports with uses and sources (upstream #1273, #1275, [`cbd13b1d4`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/cbd13b1d4), [`348f169b8`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/348f169b8)). `trustedCertificates(_:)` makes a `SignatureTrustPort` from certificates that each say what they may vouch for (`SignatureTrustUse`) and what a verdict calls them; `combineTrust(_:)` joins ports; `foreignTrust(_:)` asks your own `SignatureTrustProvider` for each check, for example a server that reads the EU trusted lists. `setTrust(_:)` takes a port, `setTimestampTrust(_:)` sets which authorities may timestamp what you seal, and setting trust marks every verdict pending and checks again. A certificate not made for signing no longer vouches for a signer (`notForSigning`). `TrustAnchors(der:name:uses:)` and `TrustAnchors(pem:name:uses:)` carry uses and a name, and `port()` returns them as a port. Given `uses` or `name` and at least one certificate, they read the certificates at once and throw `invalidInput` for one that can't be read. With `uses: nil`, no name, or no certificates, they check nothing and `setTrust(_:)` takes the 0.0.0-swift.20 path, as `TrustAnchors(der:)` does: an unreadable certificate becomes a gap at validation, and an empty list reads `.unknown` with `.noneConfigured` ([`b6273eccf`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/b6273eccf)).

The new verdict members are `trustProblem`, `trustedThrough` (the source that vouched), `trustGaps` (sources that couldn't answer), `path`, `signerName` (upstream #1270, only for a valid signature), `persistedSummary`, `shownSummary` and `invalidationPredicted` (upstream #1271), `revocationAnswered` and `qualification`.

The document verdict (upstream #1281, [`7b7217b27`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/7b7217b27), [`7ebb056eb`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/7ebb056eb)). `SignatureCapability.documentVerdict()` returns one `SignatureDocumentVerdict` for the whole file: its summaries, `decidedBy`, `coverage` and the certification's verdict. `hasPendingVerdicts()` and `hasValidationFailed()` say whether a check is due or failed. `SignatureConfig` and the settings patch gain `validationRevocation`.

Native verdicts carry no qualified status (T-1). `qualification` is always `nil` on this platform: the EU and Adobe trusted-list readers stay TypeScript. To trust signers through those lists, read them on your server, for example with upstream's `readEuTrustedLists` or `trustListRoute`, and answer through `foreignTrust(_:)` or `trustedCertificates(_:)`. `FormsAndSignatures.md` has a section, "Trust from your own server".

## Validation

At [`b6273eccf`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/b6273eccf), against an Apple engine built locally from runtime `e7735d392`, `swift test` passed on macOS arm64 and x86_64 (154, 677 and 353 tests), and `xcodebuild test -scheme EmbedPDF-Package` on the iPhone 17 simulator passed 677 and 353. `EmbedPDFUITests` timed out once there in `StageReaderModelTests.swift:80` while other builds loaded the machine, and passed all 159 on a rerun. No Rust changed after [`0642d9632`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/commit/0642d9632), where, in the dev container, `cargo test --workspace` passed 4,823 tests and 16,392 plugin conformance cases in 128 vector files replayed with no difference. `check-swift-api-coverage.py` exits 0 over 923 members (770 mapped, 153 exclusions), and `platforms/apple/docs.sh` passes strict. Not checked: a server-ordered session against a real server on a device.

## Known gaps

A `SyncConnection.aborted()` wait that is never cancelled can outlive its viewer, because the signal tells no listener when the viewer goes first: tie a long wait to a timeout or to a task that ends with the viewer.

Otherwise as in 0.0.0-swift.20.
