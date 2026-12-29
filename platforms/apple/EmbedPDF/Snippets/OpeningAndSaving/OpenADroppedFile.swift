// Open a PDF that's dropped on the reader.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct DropScreen: View {
  @State private var model = PDFReaderModel()

  var body: some View {
    PDFReaderView(model: model)
      .dropDestination(for: URL.self) { urls, _ in
        guard let url = urls.first(where: { $0.pathExtension.lowercased() == "pdf" }) else { return false }
        Task { await open(url) }
        return true
      }
  }

  private func open(_ url: URL) async {
    let hasAccess = url.startAccessingSecurityScopedResource()
    defer { if hasAccess { url.stopAccessingSecurityScopedResource() } }
    await model.open(url, name: url.lastPathComponent)
  }
}
