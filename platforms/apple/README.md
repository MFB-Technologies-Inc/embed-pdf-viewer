<!-- Generated from docs/content/native/apple/package-readme.mdx by docs/content/scripts/readmes.mjs. Edit there, then run `pnpm readme:sync`. -->

# Apple

The `EmbedPDF` Swift package opens, renders, searches, annotates, fills and signs PDF documents on
iOS 17 and macOS 14 or later, with a SwiftUI reader on top.

## Install

Add `https://github.com/MFB-Technologies-Inc/embed-pdf-swift.git` in Xcode or in
your `Package.swift`. Choose an exact version, such as `0.0.0-swift.23`. The
[Swift package tags](https://github.com/MFB-Technologies-Inc/embed-pdf-swift/tags) list newer ones.

In a `Package.swift`:

```swift
// In the package's dependencies
.package(url: "https://github.com/MFB-Technologies-Inc/embed-pdf-swift.git", exact: "0.0.0-swift.23")
// In the target's dependencies
.product(name: "EmbedPDF", package: "embed-pdf-swift"),
.product(name: "EmbedPDFUI", package: "embed-pdf-swift"),
```

Depend on `EmbedPDF` for the viewer, `EmbedPDFModels` for observable models,
and `EmbedPDFUI` for the SwiftUI views.

SwiftPM downloads the prebuilt engine, about 125 MiB, so nothing builds Rust. It needs Xcode 27.1
or later.

## Quick start

Give each PDF its own screen with `ReaderScreen(url: url).id(url)`, using the file URL.
Open only while the model is idle so the screen keeps your edits when it reappears.
Save before changing the URL. [Getting started](https://mfb-technologies-inc.github.io/embed-pdf-viewer/universal/docs/native/apple/getting-started)
builds on this reader with a tool picker, an outline and form input.

```swift
import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct ReaderScreen: View {
  let url: URL
  @State private var model = PDFReaderModel()

  var body: some View {
    PDFReaderView(model: model)
      .task {
        guard case .idle = model.phase else { return }
        await model.open(url)
      }
  }
}
```

## Documentation

[Full documentation](https://mfb-technologies-inc.github.io/embed-pdf-viewer/universal/docs/native/apple/)
