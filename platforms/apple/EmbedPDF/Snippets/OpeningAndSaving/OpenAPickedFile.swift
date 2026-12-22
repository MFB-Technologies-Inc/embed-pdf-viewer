// Open a file the user picks, inside its security-scoped access.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct PickedFileScreen: View {
  @State private var model = PDFReaderModel()
  @State private var isPicking = false

  var body: some View {
    NavigationStack {
      PDFReaderView(model: model)
        .toolbar { Button("Open") { isPicking = true } }
    }
    .fileImporter(isPresented: $isPicking, allowedContentTypes: [.pdf]) { result in
      guard case let .success(url) = result else { return }
      Task { await open(url) }
    }
  }

  private func open(_ url: URL) async {
    let hasAccess = url.startAccessingSecurityScopedResource()
    defer { if hasAccess { url.stopAccessingSecurityScopedResource() } }
    // The whole file is read before `open` returns, so access can end after it.
    await model.open(url, name: url.lastPathComponent)
  }
}
