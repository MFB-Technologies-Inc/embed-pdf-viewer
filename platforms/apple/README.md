<!-- Generated from docs/content/native/apple/package-readme.mdx by docs/content/scripts/readmes.mjs. Edit there, then run `pnpm readme:sync`. -->

# Apple

The `EmbedPDF` Swift package opens, renders, searches, annotates, fills and signs PDF documents on
iOS 17 and macOS 14 or later, with a SwiftUI reader on top.

## Install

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

Depend on `EmbedPDF` for the viewer, `EmbedPDFModels` for observable models,
and `EmbedPDFUI` for the SwiftUI views.

SwiftPM downloads the prebuilt engine, about 332 MiB, so nothing builds Rust. It needs Xcode 27.1
or later.

## Quick start

Here `url` is the PDF to open. [Getting started](https://mfb-technologies-inc.github.io/embed-pdf-viewer/universal/docs/native/apple/getting-started)
walks through each line.

```swift
import EmbedPDF
import Foundation

let viewer = try PDFViewer(ViewerConfigBuilder().search(SearchConfig()))
try await viewer.start()

let document = try await viewer.open(try Data(contentsOf: url), name: "Sample.pdf")
print("\(document.pageCount) pages")

// Each plugin you turned on is reached through a capability for one document.
let search = try await viewer.search(for: document)
for hit in try await search.findAll(SearchQuery(text: "invoice")) {
  print("page \(hit.pageIndex + 1): \(hit.snippet?.matched ?? "")")
}

try await viewer.destroy()
```

## Documentation

[Full documentation](https://mfb-technologies-inc.github.io/embed-pdf-viewer/universal/docs/native/apple/)
