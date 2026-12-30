# Security

What stays on the device, every address the SDK can contact, and how to open a PDF you can't trust.

## Everything runs on the device

The engine is a library in your app's process. Opening, rendering, searching, editing, signing and
saving all happen there, offline, and no document is uploaded. The package sends no analytics and asks
for no license key. There's no hosted engine to connect to either: the Swift package has only the local
one.

That also means a hostile file is parsed in your process. The package has no sandbox of its own around
the engine, so keep it up to date.

## Every address the SDK can contact

By default there's one: the URL you pass to `open`. The rest exist only once you configure them. The
two `URLSession` classes follow redirects, so a server can send a request on to another host.

| Request | When | Turned on by |
|---|---|---|
| GET of a document | you call `open` with a remote URL | the default ``URLSessionDocumentFetcher`` |
| POST of a hash, not the document, to a timestamp authority | you sign, with a timestamp | `timestampAuthority` and ``PDFViewer/setSignatureTransport(_:)`` |
| POST to your revocation route | after you sign | `revocation`, trust anchors and the transport |
| POST to your revocation route | you check signatures, on open included | `validationRevocation`, trust anchors and the transport |

Your own code covers the others. Annotation sync goes through the `connect` closure you write
(<doc:SyncingAnnotations>), a Submit action through your ``ActionSubmitHandler``, and a web link through
whatever opens it (<doc:LinksAndActions>).

These never happen:

- A link, an action or a script fetching something by itself.
- A script opening a website. `app.launchURL` and `getURL` do nothing: <doc:LinksAndActions>.
- Validation following an address in a certificate. It sends that address to your route, and your
  route decides whether to fetch it.
- A download of trust lists, fonts, stamps or languages. You supply the first, and the others are built
  in, on the system or yours.

For an app that must prove it, pass a ``DocumentFetcher`` that refuses everything, as the snippet below
does, and don't install a signature transport.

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
- Check every `.uri` before you open it, and show the user the address. A ``ViewerURIOpener`` gets only `http`, `https`,
  `mailto` and `tel`, but the address is still the document's.
- Don't send a Submit to the address in the file. Compare it with your own list.
- Narrow the scope to what the screen does. <doc:Permissions> has the names.
- Don't write an attachment out and open it by its name. The name comes from the file too.

A valid signature says who signed and that nothing changed since. It doesn't make a document safe to
run. <doc:Signatures> has what a verdict covers.

Redaction marks remove nothing until you apply them, and an incremental save keeps the old bytes in the
file. <doc:Redaction> has the steps.

## Report a security problem

Follow [`SECURITY.md`](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/blob/main/SECURITY.md) in the project's
repository, which says where to write. Don't open a public issue for it.

## Build without a network

The app needs nothing at run time. The build does: SwiftPM downloads two things, both from GitHub.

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
