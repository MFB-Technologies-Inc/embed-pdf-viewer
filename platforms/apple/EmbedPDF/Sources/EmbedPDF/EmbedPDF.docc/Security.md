# Security

What stays on the device, which requests the SDK can make, and how to open a PDF you can't trust.

## Everything runs on the device

The engine runs in your app's process. You can open, render, search, edit and save a local
PDF offline. Signing can run locally with a local signer. The package has no hosted engine,
analytics or license key request. Remote files, signing services and callbacks you install
can still cause network traffic.

Treat incoming PDFs as untrusted input. The package has no sandbox of its own around
the engine, so keep it up to date.

## Every address the SDK can contact

Opening a remote URL uses `URLSession.shared` by default. The session handles redirects
and authentication. ``URLSessionDocumentFetcher`` starts a GET and forwards the final status
and body to the viewer. It doesn't set an `Authorization` header or decide whether to forward
one. A protected destination can answer 401 if it receives no acceptable credentials.

For private downloads, give the document's account its own session with isolated cookies,
whether you use the standard fetcher or your own ``DocumentFetcher``. Check
the scheme, host and port before sending credentials, including on each redirect. Reject
unapproved destinations. Test redirects both within and outside the original host before
using real credentials.

For timestamp and revocation requests, use only approved HTTPS endpoints and refuse
redirects. Keep credentials and cookies separate for each account.

| Request | When | Turned on by |
|---|---|---|
| GET of a document | you call `open` with a remote URL | the default ``URLSessionDocumentFetcher`` |
| POST containing a hash of the data being timestamped | you request a signature or document timestamp | `timestampAuthority` and ``PDFViewer/setSignatureTransport(_:)`` |
| POST to your revocation route | after you sign | `revocation`, trust anchors and the transport |
| POST to your revocation route | you check signatures, on open included | `validationRevocation`, trust anchors and the transport |

Your own code covers the others. Annotation sync goes through the `connect` closure you write
(<doc:SyncingAnnotations>), a Submit action through your ``ActionSubmitHandler``, and a web link through
whatever opens it (<doc:LinksAndActions>).

The package doesn't open a website for `app.launchURL` or `getURL`. Links and Submit actions
need your code to make a request. See <doc:LinksAndActions>. For online revocation checks,
the package sends the certificate address to your route. Your server decides whether to
fetch it. The package doesn't download trust lists, fonts, stamps or languages on its own.

To check your configuration, use a test PDF and test credentials. Record the app's requests
with a debugging proxy while you open the PDF, sign it and close it. Compare the destinations
with the table and your callbacks. Repeat with the network disabled to check which operations
still work. A quiet trace covers only the paths you exercised.

For local reading, the sample below refuses URL fetches and installs no signature transport.
It doesn't restrict networking elsewhere in your app.

## Open a PDF you can't trust

A PDF can carry scripts, addresses and actions that run when it opens. The defaults are quiet: with no
actions plugin none of them runs, and a link is only reported to you.

@Snippet(path: "EmbedPDF/Snippets/Security/OpenAnUntrustedPDF")

- Leave out the actions plugin. If you need it for form buttons, leave `javascript` out, and turn off what
  runs without a click:
  `ActionsConfig(triggers: TriggerGates(document: false, page: false, annotation: false), openSequence: .off)`.
  With `openSequence` alone, showing a page can still reset the form.
- With `javascript` on, scripts can read the user's name and ID, and a form can send them along. Replace them as
  <doc:LinksAndActions> shows.
- Check every `.uri` before you open it, show the address and ask first. A ``ViewerURIOpener`` gets
  only `http`, `https`, `mailto` and `tel`, but the address is still the document's.
- Check a Submit address against your own list of HTTPS endpoints and refuse redirects.
- Narrow the scope to what the screen does. <doc:Permissions> has the names.
- Don't write an attachment out and open it by its name. The name comes from the file too.

Even a signed PDF can contain unsafe actions. A signature can stay valid after someone
fills in a field, adds a comment or signs again if the signature permits those changes.
See <doc:SignatureVerdicts#See-what-changed-since-a-signature> before displaying the results.

Redaction marks remove nothing until you apply them, and an incremental save keeps the old bytes in the
file. <doc:Redaction> has the steps.

## Report a security problem

Follow [`SECURITY.md`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/blob/main/SECURITY.md) in the project's
repository, which says where to write. Don't open a public issue for it.

## Build without a network

For a normal network build, SwiftPM downloads two things, both from GitHub.

| Download | From |
|---|---|
| The package, which has no dependencies of its own | `github.com/MFB-Technologies-Inc/embed-pdf-swift` |
| The engine, `EmbedPDFBindings.xcframework.zip` | the release of `github.com/MFB-Technologies-Inc/embed-pdf-viewer` that the package's manifest pins |

For a closed network, vendor both:

1. On a connected machine, check out the package at your tag. Download the archive from the `url` in its
   `Package.swift`, and check that `swift package compute-checksum` prints the `checksum` beside it.
2. Unzip `EmbedPDFBindings.xcframework` beside `Package.swift`.
3. In `Package.swift`, replace that target with
   `.binaryTarget(name: "EmbedPDFBindings", path: "EmbedPDFBindings.xcframework")`.
4. Add the folder to your app as a local package.

The cost is that you repeat this for every update, and SwiftPM no longer checks the binary for you.
