# Getting started

Add the package, open a PDF and search it, then change which plugins the viewer installs.

Here `url` is the file URL of the PDF to open:

@Snippet(path: "EmbedPDF/Snippets/GettingStarted/SearchADocument")

## Add the package

Add `https://github.com/MFB-Technologies-Inc/embed-pdf-swift.git` in Xcode or in
your `Package.swift`. Choose an exact version from the
[Swift package tags](https://github.com/MFB-Technologies-Inc/embed-pdf-swift/tags).

For a `Package.swift` dependency, replace `<tag>` with your chosen version.

```swift
// In the package's dependencies
.package(url: "https://github.com/MFB-Technologies-Inc/embed-pdf-swift.git", exact: "<tag>")
// In the target's dependencies
.product(name: "EmbedPDF", package: "embed-pdf-swift")
```

If you are moving from the monorepo, replace `package: "embed-pdf-viewer"` with
`package: "embed-pdf-swift"` in every EmbedPDF product reference.

The package runs on iOS 17 and macOS 14 or later, and has three products:

- `EmbedPDF`, the viewer and its typed capabilities. Every app imports it.
- `EmbedPDFModels`, observable models on the main actor. It imports no SwiftUI, so a UIKit or
  AppKit app can drive them too.
- `EmbedPDFUI`, the SwiftUI reader and the views it's built from. It re-exports
  `EmbedPDFModels` but not `EmbedPDF`, so a SwiftUI app imports `EmbedPDF` and `EmbedPDFUI`.

The engine is a prebuilt binary, `EmbedPDFBindings.xcframework.zip`, which SwiftPM downloads from
the release the manifest pins and checks against its checksum. Nothing builds Rust on your
machine.

> Important: The downloaded engine needs Xcode 27.1 or later. Its `.swiftinterface` was written by
> Swift 6.4 in Swift 5 language mode, and only the Xcode 27.1 toolchain has been checked against
> it.

> Note: The engine archive is about 332 MiB, with four slices: `ios-arm64`, `ios-sim-arm64`,
> `darwin-static-arm64` and `darwin-static-x64`. There's no x86_64 simulator slice, so an iOS
> simulator on an Intel Mac can't run it.

## Show a PDF

The snippet above is the whole flow. ``PDFViewer`` is your handle to everything. You build it
from a ``ViewerConfigBuilder`` that names the plugins you want, then call ``PDFViewer/start()``
once before you open anything.

`open(_:name:password:activate:)` gives you a ``DocumentInfo``, a tab in the viewer. You pass it
to every call that works on one document, including each plugin's accessor, such as
``PDFViewer/search(for:)``. The accessor returns a capability, here a
``SearchCapability``, that keeps the viewer alive for as long as you hold it.

Call ``PDFViewer/destroy()`` when you're done. It closes every document and finishes every
stream the viewer handed out. After it, every call throws ``PDFError/Code/instanceClosed``.

> Note: Every document call is `async` and safe from any task or actor. The engine runs on a
> thread of its own and starts your calls in the order you make them, but a call that waits on
> document work, such as an open, a save or a close, can finish after a later call.

## Change the config

A plugin you don't name isn't installed, and its accessor throws ``PDFError/Code/unsupported``.
Add a builder method for each plugin you call:

Here `data` holds the bytes of a PDF you've read, from a file or the network:

@Snippet(path: "EmbedPDF/Snippets/Plugins/ConfigureAndNavigate")

<doc:Plugins> lists every plugin, what it needs beside it, and what your app provides.

## Show it on screen

`EmbedPDFUI` has a reader in one view, `PDFReaderView`, with search, text selection, tools and
links. Its documentation shows a complete screen. When you'd rather build your own interface, the
models in `EmbedPDFModels` carry the state a view needs, whatever framework draws it.

## Next steps

- <doc:OpeningAndSaving>: URLs, passwords, save modes and your own fetcher.
- <doc:Concepts>: coordinates, identity, permissions, events, errors and cancelling.
- <doc:Text>, <doc:Annotations>, <doc:FormsAndSignatures> and <doc:DocumentStructure> for each
  plugin family.
